# ADR-0005: Preserve HTTP 200 success compatibility in the unversioned API

## Status

accepted — 2026-12-05

## References

- GitHub issue: #45
- Pull request: implementing PR for #45
- Decision gate: DG-22

## Context

The unversioned API currently returns HTTP 200 for successful resource create, update, delete, restore, and domain-action endpoints. Most CRUD resource responses use the `SuccessResponse` envelope (`message` and `data`); their list data uses `items`, `total`, `page`, and `limit`; successful deletes on those endpoints currently use an empty object as `data` rather than an empty response body. Billing, bracket-generation, root, and health endpoints already have endpoint-specific response envelopes, while authentication endpoints use the standard success envelope with endpoint-specific payloads.

Some development and feature documentation instead described REST-conventional HTTP 201 for creation and HTTP 204 for deletion. The implementation and regression tests do not follow that documentation. Changing those success statuses now would be a breaking compatibility change for any clients that strict-check the current status codes, even though 201 and 204 are conventional for new REST APIs.

DG-22 requires an explicit compatibility policy and forbids unrelated remediation pull requests from silently changing response status codes.

The audit also observed a separate error-path extractor split: most resource handlers use `JsonExtractor` and produce HTTP 400 application-envelope errors for malformed or missing required JSON fields, while match mutation and bracket-generation handlers use Axum's raw `Json` extractor and produce framework HTTP 422 plain-text rejections before application error mapping. That discrepancy is an error-semantics compatibility concern; it is documented in the endpoint reference but is not decided or normalized by this success-status ADR.

## Decision

Preserve HTTP 200 as the success-status compatibility contract for the current unversioned resource API. Successful create, update, delete, restore, and tournament resource action endpoints must continue returning HTTP 200 unless a separate endpoint-specific contract already exists.

Within that resource API contract:

- existing response envelopes remain stable rather than being unified silently;
- most CRUD endpoints use the `SuccessResponse` envelope with `message` and `data`, and their list responses keep `data.items`, `data.total`, `data.page`, and `data.limit`;
- successful delete responses on those CRUD endpoints keep HTTP 200 with an empty object in `data` rather than HTTP 204 or an empty body;
- restore, generation, and state-transition actions keep HTTP 200 with their existing response payload shapes;
- billing, bracket-generation, root, and health endpoints retain their endpoint-specific response envelopes; authentication endpoints retain their endpoint-specific payload contracts within the standard success envelope;
- error statuses and error shapes are not frozen by this decision, but changing them is a deliberate contract change rather than incidental cleanup.

Documentation, smoke tests, regression tests, and new endpoints in the unversioned API must follow this success-status compatibility policy. A future migration to REST-conventional 201/204, a hybrid endpoint-family policy, or revised response envelopes requires an explicit versioning/compatibility/communication plan and a superseding ADR before implementation.

## Consequences

The documented contract now matches the implementation and existing regression expectations, so security and correctness remediation can proceed without accidental success-status breakage. Clients can rely on the current unversioned API's success statuses, while contributors lose the freedom to "correct" individual endpoints to 201 or 204 ad hoc.

This preserves a less REST-conventional API and does not prejudge a future versioned migration. Any future migration must account for strict client status checks, generated documentation, smoke tests, and regression tests as one coordinated compatibility change.

## Alternatives considered

- **Migrate the current API to 201/204 now:** rejected because it would silently break clients of the unversioned API and violate the DG-22 interim invariant without a versioning or communication plan.
- **Use a hybrid per-endpoint-family policy:** rejected for the current API because it would preserve ambiguity and make future endpoint behavior harder to predict; it may be reconsidered only as part of an explicit versioned contract.
- **Leave behavior undocumented:** rejected because the existing documentation drift already caused contradictory implementation guidance and review expectations.
