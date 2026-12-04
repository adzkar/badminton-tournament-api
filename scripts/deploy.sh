#!/bin/bash
set -euo pipefail

COMPOSE=(docker compose -f docker-compose.prod.yml)
VERIFY_URL="${VERIFY_URL:-http://localhost/health/ready}"
DEPLOYMENT_PHASE="preflight"

log() {
  printf '%s\n' "$*"
}

warn_failed_deployment() {
  local exit_code=$?
  if [ "${exit_code}" -ne 0 ]; then
    case "${DEPLOYMENT_PHASE}" in
      migration)
        printf '%s\n' "Deployment failed during migration. The API and nginx may remain stopped; inspect the error above and follow the rollback steps in docs/deployment_runbook.md before restarting the previous version." >&2
        ;;
      rollout|verification)
        printf '%s\n' "Deployment failed during rollout or verification. The API or nginx may be partially running; inspect service state and follow docs/deployment_runbook.md before deciding whether to keep traffic enabled or roll back." >&2
        ;;
      *)
        printf '%s\n' "Deployment failed before application rollout. Inspect the error above and follow docs/deployment_runbook.md as applicable." >&2
        ;;
    esac
  fi
}

trap warn_failed_deployment EXIT

wait_for_healthy() {
  local service="$1"
  local timeout_seconds="${2:-90}"
  local deadline=$((SECONDS + timeout_seconds))
  local container_ids
  local container_id
  local status

  log "Waiting for ${service} to become healthy..."
  while [ "${SECONDS}" -lt "${deadline}" ]; do
    container_ids="$("${COMPOSE[@]}" ps -q "${service}" 2>/dev/null || true)"
    if [ -n "${container_ids}" ]; then
      while IFS= read -r container_id; do
        if [ -z "${container_id}" ]; then
          continue
        fi
        status="$(docker inspect --format '{{.State.Health.Status}}' "${container_id}" 2>/dev/null || true)"
        if [ "${status}" = "healthy" ]; then
          log "${service} is healthy."
          return 0
        fi
      done <<< "${container_ids}"
    fi
    sleep 2
  done

  printf '%s\n' "Timed out waiting for ${service} to become healthy." >&2
  "${COMPOSE[@]}" ps "${service}" >&2 || true
  return 1
}

verify_migration_status_applied() {
  local output
  output="$("${COMPOSE[@]}" run -T --rm --no-deps api ./migration status)"
  printf '%s\n' "${output}"
  if [[ "${output}" == *Pending* ]]; then
    printf '%s\n' "Migration status still reports pending migrations after migration up; stopping rollout." >&2
    return 1
  fi
}

wait_for_http_ok() {
  local url="$1"
  local timeout_seconds="${2:-60}"
  local deadline=$((SECONDS + timeout_seconds))

  log "Verifying HTTP readiness at ${url}..."
  while [ "${SECONDS}" -lt "${deadline}" ]; do
    if curl -fsS --max-time 3 "${url}" >/dev/null 2>&1; then
      log "HTTP readiness check passed."
      return 0
    fi
    sleep 2
  done

  printf '%s\n' "Timed out waiting for HTTP readiness at ${url}." >&2
  return 1
}

if ! command -v curl >/dev/null 2>&1; then
  printf '%s\n' "curl is required on the deployment host for post-rollout verification." >&2
  exit 1
fi

DEPLOYMENT_PHASE="build"
log "Building API image..."
"${COMPOSE[@]}" build api

DEPLOYMENT_PHASE="dependencies"
log "Starting PostgreSQL and Redis..."
"${COMPOSE[@]}" up -d db redis
wait_for_healthy db 90
wait_for_healthy redis 60

DEPLOYMENT_PHASE="migration"
log "Stopping API and nginx before running migrations..."
"${COMPOSE[@]}" stop api nginx

log "Checking migration status before applying changes..."
"${COMPOSE[@]}" run -T --rm --no-deps api ./migration status

log "Applying pending migrations..."
"${COMPOSE[@]}" run -T --rm --no-deps api ./migration up

log "Verifying migration status after applying changes..."
verify_migration_status_applied

DEPLOYMENT_PHASE="rollout"
log "Starting API..."
"${COMPOSE[@]}" up -d api
wait_for_healthy api 90

DEPLOYMENT_PHASE="verification"
log "Starting nginx..."
"${COMPOSE[@]}" up -d nginx
wait_for_http_ok "${VERIFY_URL}" 60

log "Deployment complete."
log "Check status: ${COMPOSE[*]} ps"
log "View logs: ${COMPOSE[*]} logs -f"
