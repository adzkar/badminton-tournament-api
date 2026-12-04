# ADR-0002: Support single-host Docker deployment

## Status

accepted — 2026-12-04

## References

- GitHub issue: #46
- Pull request: the implementing pull request for #46
- Decision gate: DG-21

## Context

The repository contained a production Dockerfile and Compose file, but the path was not complete enough to support as a deployment mechanism: dependency startup did not wait for database health, the API had no readiness healthcheck, nginx did not wait for a ready API, and deployment verification depended on fixed sleeps. At the same time, the project benefits from a small, understandable single-host deployment path that matches its current operational scale.

`docker-compose.yml` is only a local development convenience for PostgreSQL and Redis. It is not a production API topology.

## Decision

Support Docker as an API deployment path only for the reference single-host topology defined by `Dockerfile`, `docker-compose.prod.yml`, `nginx.conf`, and [the deployment runbook](../deployment_runbook.md). In that topology, nginx is the external entry point, the API is not directly host-published, PostgreSQL and Redis run as health-checked Compose services, the API starts only after its dependencies are healthy, and nginx starts only after the API reports `/health/ready` as healthy.

The production API container listens on the fixed internal port 3000 expected by nginx. Operators change nginx's external port mapping rather than overriding the API container port. Managed external PostgreSQL or Redis topologies are not part of the validated reference deployment; adapting Compose for them is an operator-owned change.

## Consequences

Docker deployment support is now explicit and testable instead of implied. The runtime image must retain the migration binary and the tooling needed by its healthcheck. Compose v2 and a maintenance-window rollout are operational prerequisites. This decision does not claim high availability, zero-downtime deployment, multi-host orchestration, or validated managed-service topology support.

## Alternatives considered

- **Declare Docker unsupported:** rejected because the repository already needed a small self-contained deployment path and the remaining gaps were operational rather than fundamental.
- **Claim general Docker/Kubernetes support:** rejected because only the single-host Compose topology is implemented and verified; broader orchestration would require separate design and validation.
