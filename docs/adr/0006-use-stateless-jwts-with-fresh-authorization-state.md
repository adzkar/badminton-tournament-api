# ADR-0006: Use stateless JWTs with fresh per-request authorization state

## Status

accepted — 2026-12-06

## References

- GitHub issue: #1
- Pull request: decision-record PR for #1
- Decision gate: DG-12

## Context

Issue #1 finding 14 identified that 24-hour JWTs, non-revoking logout, and authorization based only on embedded role claims could leave deleted or demoted users with stale access. DG-12 offered current-state reloads, token versions or server revocation, short-lived access tokens with refresh tokens, or a documented hybrid.

PR #18 implemented the current-state reload option before the ADR framework existed. That behavior is documented in [the README](../../README.md), [the API endpoint reference](../api_endpoints.md), and [the RBAC guide](../rbac_system.md), and is covered by `tests/auth_token_freshness.rs`. This record makes the implemented lifecycle the DG-12 decision; it does not change behavior.

## Decision

Use stateless JWT access tokens that expire 24 hours after login.

For every protected request, authentication must validate the token signature and expiry, then reload the current non-soft-deleted user and current role assignments from PostgreSQL. Embedded email and role claims are stale snapshots only and must be replaced with current database state before authorization checks. User deletion, demotion, and promotion therefore take effect on the next protected request.

`POST /auth/logout` remains a client-side semantic contract: clients must discard the token, but logout does not cryptographically revoke it. A copied token can remain usable until its 24-hour expiry while the user remains non-deleted and currently authorized.

A different token lifetime, server-side token versions or revocation, a refresh-token flow, or a hybrid lifecycle requires a superseding ADR before implementation.

## Consequences

Authorization freshness no longer depends on token reissue, but every protected request pays indexed PostgreSQL lookups for current user and role state. Those lookups are part of the security contract and must not be removed as a performance optimization without a superseding decision.

Logout cannot be relied on for cryptographic revocation. The accepted exposure is that a copied token for a still-active user can authenticate until expiry, although deletion and role changes still take effect on the next request. This preserves simple stateless token validation and avoids server-side session state, but it does not mitigate token theft by itself.

## Alternatives considered

- **Trust embedded token roles:** rejected because it preserves the stale-authorization defect identified in DG-12.
- **Token versions or server revocation:** not selected for the current policy because they require persistent token state and disciplined write-path updates on every user, role, and logout event. A future superseding ADR may adopt them.
- **Short-lived access tokens plus refresh tokens:** not selected for the current policy because the flow is substantially more machinery and a copied access token still remains valid for some window. A future superseding ADR may reconsider the lifetime and refresh model together.
