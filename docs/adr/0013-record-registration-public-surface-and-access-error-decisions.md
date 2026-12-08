# ADR-0013: Record registration, public-surface, and access-error decisions

## Status

accepted — 2026-12-09

## References

- GitHub issues: #1, #6; QR token design in #92
- Pull request: documentation PR recording these decisions; DG-03 behavior shipped in #13
- Decision gates: DG-01 (deferred), DG-02 (partly decided, open), DG-03 (resolved)

## Context

The closeout audits on #1 and #6 found DG-01, DG-02, and DG-03 enforced or documented but without a recorded product decision, and the numeric `role_id` input on `/users` undecided.

## Decision

**DG-01 is explicitly deferred.** `POST /auth/register` keeps returning 403 and creates no user. Only a superadmin creates users, including viewers. Viewers have no financial access.

**DG-02 is partly decided and stays open.**

- The 22 public method/path pairs in the [endpoint policy matrix](../endpoint_policy_matrix.md) are the confirmed inventory, including both QR player-registration endpoints and the public second-place-rankings view. Rate limits follow [ADR-0007](0007-rate-limit-auth-and-public-mutations.md).
- The QR player-registration endpoints are to require a signed or expiring token. The design is open in #92. Until it is implemented, current behavior stays: no token, player-to-tournament binding, duplicate rejection, and the existing input and rate limits.

**DG-03 is resolved.** Unauthorized tournament access returns a uniform 403 before resource lookup. Resource-specific 404 responses are returned only after authorization. An unauthorized request never yields an empty or filtered list.

**Numeric `role_id` is kept.** The superadmin-only `/users` create and update requests keep accepting `role_id`. Switching to role names is deferred to avoid breaking existing clients.

## Consequences

No behavior changes with this record. Anyone holding a QR link can still register that player until #92 is implemented. Requiring a token will change a public contract, so it needs its own ADR. Clients of `/users` stay coupled to role IDs. Revisiting DG-01 or `role_id` needs a superseding ADR.

## Alternatives considered

- **Open viewer-only self-registration:** not chosen; no current need was identified.
- **Protect second-place rankings:** not chosen; it stays part of the public viewer surface.
- **Uniform 404 for unauthorized reads:** not chosen; the 403 already precedes lookup.
- **Accept or require role names on `/users`:** not chosen for now.
