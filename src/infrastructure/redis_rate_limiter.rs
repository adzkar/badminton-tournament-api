use std::time::Duration;

use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use thiserror::Error;
use uuid::Uuid;

use crate::config::{redacted_url, RateLimitConfig};

const RATE_LIMIT_WINDOW_MS: u64 = 60_000;
const REDIS_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const REDIS_RESPONSE_TIMEOUT: Duration = Duration::from_secs(1);
const REDIS_EVALUATION_TIMEOUT: Duration = Duration::from_secs(2);
const REDIS_CONNECTION_RETRIES: usize = 2;
const RATE_LIMIT_SCRIPT: &str = r#"
local time = redis.call('TIME')
local now = tonumber(time[1]) * 1000 + math.floor(tonumber(time[2]) / 1000)
local window_ms = tonumber(ARGV[1])
local member = ARGV[2]
local blocked_retry_ms = 0

for index, key in ipairs(KEYS) do
    local limit = tonumber(ARGV[index + 2])
    redis.call('ZREMRANGEBYSCORE', key, 0, now - window_ms)
    local count = redis.call('ZCARD', key)

    if count >= limit then
        local oldest = redis.call('ZRANGE', key, 0, 0, 'WITHSCORES')
        local retry_ms = window_ms
        if oldest[2] then
            retry_ms = math.max(1, window_ms - (now - tonumber(oldest[2])))
        end
        if retry_ms > blocked_retry_ms then
            blocked_retry_ms = retry_ms
        end
    end
end

if blocked_retry_ms > 0 then
    return {0, blocked_retry_ms}
end

for _, key in ipairs(KEYS) do
    redis.call('ZADD', key, now, member)
    redis.call('PEXPIRE', key, window_ms)
end

return {1, 0}
"#;

/// One distributed rate-limit dimension evaluated atomically with related dimensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitRule {
    pub bucket: &'static str,
    pub group: String,
    pub subject: String,
    pub limit: u32,
}

impl RateLimitRule {
    /// Create a rule keyed by a privacy-preserving hash of its group and subject.
    pub fn new(
        bucket: &'static str,
        group: impl Into<String>,
        subject: impl Into<String>,
        limit: u32,
    ) -> Self {
        Self {
            bucket,
            group: group.into(),
            subject: subject.into(),
            limit,
        }
    }
}

/// Result of an atomic distributed rate-limit evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitDecision {
    /// All evaluated dimensions have capacity for this request.
    Allowed,
    /// At least one dimension is exhausted; no dimension was incremented.
    Limited { retry_after: Duration },
}

/// Operational failure of the distributed rate-limit store.
#[derive(Debug, Error)]
pub enum RateLimitStoreError {
    #[error("rate limit store unavailable")]
    StoreUnavailable,

    #[error("rate limit store returned an unexpected response")]
    StoreProtocol,

    #[error("rate limit rules are invalid")]
    InvalidRule,
}

/// Redis-backed sliding-window rate limiter shared by application instances.
#[derive(Clone)]
pub struct RedisRateLimiter {
    connection: redis::aio::ConnectionManager,
    config: RateLimitConfig,
    hash_key: [u8; 32],
}

impl RedisRateLimiter {
    /// Connect to Redis and derive the key used to protect rate-limit identities.
    ///
    /// `hash_key_material` should be the deployment JWT secret. It is stretched with HKDF
    /// using a rate-limit-specific context so raw emails, IPs, and player IDs are not stored in Redis.
    pub async fn connect(
        config: &RateLimitConfig,
        hash_key_material: &str,
    ) -> Result<Self, RateLimitStoreError> {
        let redis_target = redacted_url(&config.redis_url, "<invalid redis url>");
        let client = redis::Client::open(config.redis_url.as_str()).map_err(|error| {
            tracing::error!(
                error_kind = ?error.kind(),
                redis_target = %redis_target,
                "failed to initialize redis rate-limit client"
            );
            RateLimitStoreError::StoreUnavailable
        })?;

        let connection_config = redis::aio::ConnectionManagerConfig::new()
            .set_connection_timeout(Some(REDIS_CONNECT_TIMEOUT))
            .set_response_timeout(Some(REDIS_RESPONSE_TIMEOUT))
            .set_number_of_retries(REDIS_CONNECTION_RETRIES);
        let mut connection = client
            .get_connection_manager_with_config(connection_config)
            .await
            .map_err(|error| {
                tracing::error!(
                    error = %error,
                    redis_target = %redis_target,
                    "failed to connect to redis rate-limit store"
                );
                RateLimitStoreError::StoreUnavailable
            })?;

        let _: String = redis::cmd("PING")
            .query_async(&mut connection)
            .await
            .map_err(|error| {
                tracing::error!(
                    error = %error,
                    redis_target = %redis_target,
                    "redis rate-limit store ping failed"
                );
                RateLimitStoreError::StoreUnavailable
            })?;

        tracing::info!(
            redis_target = %redis_target,
            "redis rate-limit store connected"
        );

        Ok(Self {
            connection,
            config: config.clone(),
            hash_key: derive_hash_key(hash_key_material),
        })
    }

    #[cfg(test)]
    pub(crate) fn from_parts_for_test(
        connection: redis::aio::ConnectionManager,
        config: RateLimitConfig,
    ) -> Self {
        Self {
            connection,
            config,
            hash_key: derive_hash_key("test-rate-limit-hash-key"),
        }
    }

    /// Return the validated rate-limit configuration used by this limiter.
    pub fn config(&self) -> &RateLimitConfig {
        &self.config
    }

    /// Atomically evaluate all dimensions and increment them only when every one allows the request.
    pub async fn check_all(
        &self,
        rules: &[RateLimitRule],
    ) -> Result<RateLimitDecision, RateLimitStoreError> {
        if rules.is_empty() {
            return Ok(RateLimitDecision::Allowed);
        }
        if rules.iter().any(|rule| rule.limit == 0) {
            return Err(RateLimitStoreError::InvalidRule);
        }

        let keys: Vec<String> = rules.iter().map(|rule| self.key(rule)).collect();
        let member = Uuid::new_v4().to_string();
        let mut command = redis::cmd("EVAL");
        command.arg(RATE_LIMIT_SCRIPT).arg(keys.len());
        for key in &keys {
            command.arg(key);
        }
        command.arg(RATE_LIMIT_WINDOW_MS).arg(member);
        for rule in rules {
            command.arg(rule.limit);
        }

        let mut connection = self.connection.clone();
        let evaluation = tokio::time::timeout(
            REDIS_EVALUATION_TIMEOUT,
            command.query_async::<(i64, i64)>(&mut connection),
        )
        .await;
        let (allowed, retry_ms) = match evaluation {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                tracing::error!(
                    error = %error,
                    rule_count = rules.len(),
                    "redis rate-limit evaluation failed"
                );
                return Err(RateLimitStoreError::StoreUnavailable);
            }
            Err(_) => {
                tracing::error!(
                    timeout_ms = REDIS_EVALUATION_TIMEOUT.as_millis(),
                    rule_count = rules.len(),
                    "redis rate-limit evaluation timed out"
                );
                return Err(RateLimitStoreError::StoreUnavailable);
            }
        };

        if allowed == 1 {
            return Ok(RateLimitDecision::Allowed);
        }
        if allowed == 0 && retry_ms >= 0 {
            return Ok(RateLimitDecision::Limited {
                retry_after: Duration::from_millis(retry_ms as u64),
            });
        }

        tracing::error!(
            allowed,
            retry_ms,
            "redis rate-limit script returned an unexpected result"
        );
        Err(RateLimitStoreError::StoreProtocol)
    }

    fn key(&self, rule: &RateLimitRule) -> String {
        key_with_prefix(&self.config.key_prefix, &self.hash_key, rule)
    }
}

fn key_with_prefix(prefix: &str, hash_key: &[u8; 32], rule: &RateLimitRule) -> String {
    let group_hash = keyed_hash(hash_key, &rule.group);
    let subject_hash = keyed_hash(hash_key, &rule.subject);
    format!(
        "{}:rl:{}:{}:{}",
        prefix, group_hash, rule.bucket, subject_hash
    )
}

fn derive_hash_key(hash_key_material: &str) -> [u8; 32] {
    let hkdf = Hkdf::<Sha256>::new(
        Some(b"badminton-rate-limit-redis-v1"),
        hash_key_material.as_bytes(),
    );
    let mut key = [0_u8; 32];
    hkdf.expand(b"redis-key-hashing", &mut key)
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    key
}

fn keyed_hash(hash_key: &[u8; 32], part: &str) -> String {
    type HmacSha256 = Hmac<Sha256>;

    let mut mac = <HmacSha256 as Mac>::new_from_slice(hash_key)
        .expect("HMAC-SHA256 accepts keys of any length");
    mac.update(&(part.len() as u64).to_be_bytes());
    mac.update(part.as_bytes());
    format!("{:x}", mac.finalize().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_deterministic_and_hashed() {
        let rule = RateLimitRule::new("login-email-ip", "User@example.com", "127.0.0.1", 5);

        let hash_key = derive_hash_key("test-rate-limit-hash-key");
        let key = key_with_prefix("test_prefix", &hash_key, &rule);
        assert_eq!(key, key_with_prefix("test_prefix", &hash_key, &rule));
        assert!(!key.contains("User@example.com"));
        assert!(!key.contains("127.0.0.1"));
        assert!(key.starts_with("test_prefix:rl:"));
        assert!(key.contains(":login-email-ip:"));

        let other_key = derive_hash_key("other-test-rate-limit-hash-key");
        assert_ne!(key, key_with_prefix("test_prefix", &other_key, &rule));
    }
}
