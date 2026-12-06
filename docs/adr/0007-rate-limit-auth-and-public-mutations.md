# ADR-0007: Rate-limit authentication and public mutation endpoints with Redis

## Status

accepted — 2026-12-06

## References

- GitHub issue: #1, #44
- Pull request: decision-record PR for #1 and #44
- Decision gate: DG-13

## Context

Issue #1 finding 16 identified login, logout, user registration, and public QR player registration as unthrottled online mutation endpoints and established that having no rate limiting was unacceptable. Issue #44 owned the implementation mechanics. PR #17 implemented Redis-backed distributed rate limiting before the ADR framework existed, and the behavior is documented in [the README](../../README.md) and [the endpoint policy matrix](../endpoint_policy_matrix.md). This record finalizes the implemented scope, dimensions, defaults, and operational constraints as DG-13; it does not change behavior.

## Decision

Apply atomic one-minute sliding-window limits, shared through Redis, to exactly these endpoint-specific classes:

| Endpoint | Default limits and dimensions |
| --- | --- |
| `POST /auth/login` | 5 per minute per normalized email+client-IP pair and 30 per minute per client IP |
| `POST /auth/logout` | 60 per minute per client IP |
| `POST /auth/register` | 10 per minute per client IP |
| `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | 10 per minute per player+client-IP pair and 60 per minute per client IP |

The disabled user-registration endpoint remains limited even though public self-registration returns `403 Forbidden`. Login emails are trimmed and lowercased before key derivation, and valid player UUIDs are canonicalized before key derivation. No other endpoint has an endpoint-specific distributed rate limit under this decision, including the public QR player-detail read. Expanding or reducing this scope, or changing a key dimension, requires a superseding ADR.

The defaults can be tuned per environment with positive-integer overrides: `RATE_LIMIT_LOGIN_EMAIL_IP_PER_MINUTE`, `RATE_LIMIT_LOGIN_IP_PER_MINUTE`, `RATE_LIMIT_LOGOUT_IP_PER_MINUTE`, `RATE_LIMIT_REGISTRATION_IP_PER_MINUTE`, `RATE_LIMIT_QR_PLAYER_IP_PER_MINUTE`, and `RATE_LIMIT_QR_IP_PER_MINUTE`. For those six threshold variables, zero, empty, malformed, or negative values are invalid rather than a way to disable protection. `RATE_LIMIT_KEY_PREFIX` namespaces Redis keys.

Client IPs come from the direct socket peer by default. `RATE_LIMIT_TRUST_PROXY_HEADERS=true` may be enabled only when every request passes through a trusted reverse proxy that overwrites client-supplied `X-Forwarded-For` values. The reference nginx ingress is that trusted edge and discards upstream forwarding chains; placing another CDN or load balancer in front of it requires reviewing the edge rewrite and trusted-IP behavior before enabling proxy trust.

`REDIS_URL` is required and must use `redis://` or `rediss://` because counters are shared across application instances; a Redis-compatible server such as Valkey may provide that endpoint. Emails, client IPs, and player identifiers are stored only as keyed HMAC-SHA256 values derived from the deployment JWT secret with HKDF and rate-limit-specific domain separation. If Redis cannot be reached at startup, the application refuses to start; if evaluation fails while serving a limited endpoint, that endpoint fails closed with a generic HTTP 503 and short `Retry-After`. A throttled request receives a generic HTTP 429 with `Retry-After` that does not reveal whether an account, player, or tournament exists.

The multi-key Lua script expects one logical Redis endpoint and keyspace. Redis Cluster deployments that shard keys across hash slots are not supported by the current limiter; adopting one requires a validated design and superseding ADR.

## Consequences

Authentication and public mutation throttling remains consistent across application instances sharing the same Redis key namespace and cannot be bypassed by distributing requests across those instances. Redis availability is a hard dependency for startup and for the limited endpoints; this is deliberate fail-closed behavior rather than a best-effort control.

Operators can tune thresholds within the supported positive-integer overrides, but changing endpoint scope, dimensions, identity handling, proxy-trust semantics, or the Redis topology is an architectural decision. The intentionally narrow scope also means other API endpoints are not protected by this endpoint-specific limiter merely because these classes are covered.

## Alternatives considered

- **No rate limiting:** rejected because DG-13 establishes that unthrottled authentication and public mutation endpoints are not acceptable.
- **Per-process in-memory limiting:** rejected because counters would diverge across application instances and horizontal scaling would multiply the effective limit.
- **Always trusting forwarding headers:** rejected because clients can spoof `X-Forwarded-For` when the trusted edge does not overwrite it.
- **Cluster-sharded Redis keys:** not adopted because the atomic multi-key script is written for one logical keyspace and does not constrain keys to one cluster hash slot.
