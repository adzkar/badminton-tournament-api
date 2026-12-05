# Deployment and Migration Runbook

This runbook defines the supported container deployment path and the explicit production migration process.

## Deployment decisions

- **DG-11:** Merged migrations are immutable. Schema and data corrections are forward-only reviewable migrations; manual remediation is permitted only as a documented and approved runbook step when a migration cannot express the correction safely. See [ADR-0003](adr/0003-use-forward-only-explicit-production-migrations.md).
- **DG-21:** Docker is a supported API deployment path for the single-host topology defined by `Dockerfile`, `docker-compose.prod.yml`, and `nginx.conf`. The API is built as a production container image, receives traffic through nginx, and uses non-localhost Compose service endpoints for PostgreSQL and Redis. `docker-compose.yml` remains a local development convenience for PostgreSQL and Redis only. The Compose deployment is not a high-availability or zero-downtime platform. See [ADR-0002](adr/0002-support-single-host-docker-deployment.md).
- **DG-23:** Production migrations are an explicit deployment step. The API does not run migrations hidden at startup. `scripts/deploy.sh` runs the migration binary before application rollout and fails the deployment if migration inspection or execution fails. See [ADR-0003](adr/0003-use-forward-only-explicit-production-migrations.md).

## Required production configuration

The Docker host must provide Docker Engine and Docker Compose v2 (`docker compose`). The deployment script does not use the end-of-life `docker-compose` v1 command. Run it from the repository root.

Before deployment, ensure the production environment deliberately sets:

- `APP_ENV=production`
- a strong unique `JWT_SECRET` from the deployment secret manager
- `DATABASE_URL` using the Compose service host (`db`), or an external PostgreSQL endpoint only as an operator-owned adaptation outside the validated reference topology; never use a container-local `localhost` value
- `REDIS_URL` using the Compose service host (`redis`), or an external Redis-compatible endpoint only as an operator-owned adaptation outside the validated reference topology
- an exact production `CORS_ALLOWED_ORIGINS` allowlist
- `RATE_LIMIT_TRUST_PROXY_HEADERS=true` only for the documented nginx-fronted topology described in `README.md`
- `APP_IMAGE_TAG` as a unique release tag when image-level rollback without rebuilding is required; without it, Compose uses the mutable `tournament-api:local` tag and rollback requires rebuilding the previous release source

Do not override the API container's internal `HOST` or `PORT` in this reference topology. nginx proxies to `api:3000`, and Compose pins the container bind address to `0.0.0.0:3000`. Change the nginx host port mapping or `VERIFY_URL` for external exposure instead.

Do not paste production secret values into shell history, logs, pull requests, or this runbook.

## Migration preflight and backup

Constraint and data migrations follow [docs/database_integrity_preflight.md](database_integrity_preflight.md). Before running the deployment script:

1. Review the migration chain and identify schema rewrites, constraint validation, data cleanup, destructive steps, and lock impact. Destructive or data-remediation work must be called out and approved before execution; the deployment must not silently delete or rewrite user data.
2. Run the integrity preflight against the target database or a current sanitized copy when the migration adds constraints. Record violation counts and the cleanup decision in the migration pull request or operational ticket. Redact user-identifying values.
3. Complete any approved cleanup migration or manual remediation first, then re-run the preflight until the data is clean or the migration is explicitly documented as tolerant of existing rows.
4. Take a backup or point-in-time snapshot and verify that the restore procedure for the hosting platform is available. A logical backup can be captured from the Compose database with:

   ```bash
   docker compose -f docker-compose.prod.yml exec -T db sh -c 'pg_dump -U "$POSTGRES_USER" "$POSTGRES_DB"' > backup-before-migration.sql
   ```

   Store the backup in the approved backup location with the same access controls as production data. The root-level shell redirection file is only a temporary example, not the final backup store; `backup*.sql` files there are excluded from Git and Docker build contexts, but move the dump promptly.

## Normal rollout ordering

Run the deployment from the repository root on the Docker host:

```bash
bash scripts/deploy.sh
```

`VERIFY_URL` defaults to `http://localhost/health/ready`. Override it when nginx is exposed on another host or port, for example:

```bash
VERIFY_URL=http://127.0.0.1:8080/health/ready bash scripts/deploy.sh
```

The script performs the rollout in this order:

1. Build the API image (`tournament-api:${APP_IMAGE_TAG:-local}`), which also contains the `migration` binary.
2. Start PostgreSQL and Redis, then poll their Docker healthchecks instead of sleeping for a fixed interval.
3. Stop the API and nginx so application writes are quiesced before schema or data migration work.
4. Run `./migration status`, then `./migration up`, then `./migration status` again in one-off containers. Any non-zero exit stops the deployment immediately, and the post-migration status check fails the rollout if any migration still reports `Pending`; failures are not hidden or converted into success output.
5. Start the API and wait until its `/health/ready` Docker healthcheck reports healthy.
6. Start nginx only after the API is healthy.
7. Verify `/health/ready` through the external nginx endpoint before reporting success.

The ordering is deliberate: dependencies become healthy first, writes are stopped before migration, migration completion is verified before application rollout, and external traffic is restored only after readiness succeeds.

## Manual migration inspection

When diagnosing rather than deploying, operators can run the same explicit migration commands after the database is healthy:

```bash
docker compose -f docker-compose.prod.yml run -T --rm --no-deps api ./migration status
docker compose -f docker-compose.prod.yml run -T --rm --no-deps api ./migration up
```

Do not use a shell `sleep` as a database readiness gate, and do not append shell fallbacks that make a failed migration look successful.

## Post-rollout verification

After `scripts/deploy.sh` completes, verify all of the following:

```bash
docker compose -f docker-compose.prod.yml ps
docker compose -f docker-compose.prod.yml logs --tail=100 api
curl -fsS http://localhost/health/ready
```

Expected results:

- PostgreSQL, Redis, and the API report `healthy` in Docker status.
- Migration status shows no pending migrations.
- `/health/ready` returns HTTP 200 with `{"status":"ok"}`.
- API logs contain no migration, database-connectivity, or configuration errors. Logs must not contain tokens, passwords, JWT secrets, complete DSNs, or sensitive parameter values.

## Failure response and rollback

If migration inspection or execution fails, the deployment script exits before starting the API or nginx. Do not restart the previous application version blindly: first inspect the migration error, determine which migrations actually applied, and assess whether the database is compatible with the previous application image.

Rollback expectations:

1. Stop the API and nginx if they are running.
2. Restore the pre-migration backup or point-in-time snapshot for destructive/data-remediation migrations, for failed migrations whose partial state is uncertain, or whenever the down migration is not verified and safe. Use the hosting platform's tested restore procedure rather than improvising against production data.
3. Use `./migration down` only when the specific migration chain is known to be reversible, the reversal will not destroy needed data, and the previous application version is compatible with the resulting schema. This is an explicit operator decision, never an automatic deployment step.
4. Redeploy the previous application version only after database rollback or compatibility is confirmed. If operators set a unique `APP_IMAGE_TAG` for each release and retain those images, redeploy that tag without rebuilding, for example with `APP_IMAGE_TAG=<previous-release-tag> docker compose -f docker-compose.prod.yml up -d api`, then wait for API health before starting nginx. Otherwise check out the previous release source in a clean worktree, rebuild its image with the intended rollback tag, and deploy that known ref; never treat uncommitted working-tree state as a rollback artifact.
5. Repeat the readiness verification above before restoring external traffic.

For backwards-compatible additive migrations, application rollback may be possible without database rollback if the prior version is known to tolerate the newer schema. Record that decision in the incident or deployment notes. For constraint tightening, type changes, data cleanup, or destructive migrations, treat the verified backup/snapshot as the default rollback mechanism.

## Operational limits

- The Compose deployment uses a maintenance-window rollout and does not promise zero downtime.
- PostgreSQL and Redis data volumes are persistent Docker volumes. Routine deployment must not use `docker compose down -v`; removing volumes is data destruction.
- The validated reference topology uses the bundled PostgreSQL and Redis services. `DATABASE_URL` and `REDIS_URL` may deliberately point at external endpoints, but the stock Compose file still models and health-checks its bundled services; adapting that topology for managed services is an operator-owned change. External service backup, failover, and restoration procedures are owned by the service provider or database operator.
- This runbook does not replace the migration-specific safety checklist. Every constraint or index migration still needs the evidence required by [docs/database_integrity_preflight.md](database_integrity_preflight.md).
