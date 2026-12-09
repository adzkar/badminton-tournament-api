# Endpoint Policy Matrix

This is the canonical endpoint × policy matrix for the HTTP API. It is audited against the actual router assembly in `src/api/router.rs` and `src/app.rs`; when those files change routes, middleware, public representations, or rate-limit matching, update this matrix in the same pull request.

## Policy terms

- **Auth** means `auth_middleware`: a Bearer JWT is required, and the middleware reloads the current non-soft-deleted user and role assignments before the request reaches authorization middleware or a handler.
- **superadmin** means the `superadmin` role. **admin+superadmin** means the `admin` or `superadmin` role.
- **Tournament scope** means the service layer additionally applies `TournamentAccessPolicy`: superadmins may access every tournament, while admins must be assigned to the effective tournament. Nested resources must belong to the tournament in the path; routes without a tournament ID derive it from their parent resource.
- **Public minimized variant** is the `/public` endpoint intentionally exposing a minimized representation of the same underlying resource. It does not mean the administrative endpoint is public.
- **Rate limit** names the Redis-backed distributed rate-limit class applied only to the named fixed authentication path or exact QR route shape. Unless a row names a class, no distributed endpoint-specific rate limit applies.
- Public endpoints never honor `include_deleted`; they return active rows only and suppress soft-deleted related display data. Depending on the response shape, rows that cannot be rendered without active embedded relations are omitted, nullable embedded objects serialize as `null`, and unavailable player community labels may fall back to `"Unknown"`; deleted names and administrative metadata are not exposed.

Rate-limit defaults are per minute:

| Class | Endpoint | Default dimensions |
| --- | --- | --- |
| `login` | `POST /auth/login` | 5 per email+IP and 30 per IP |
| `logout` | `POST /auth/logout` | 60 per IP |
| `registration` | `POST /auth/register` | 10 per IP |
| `qr-registration` | `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | 10 per player+IP and 60 per IP |

A limited request returns HTTP 429 with `Retry-After` and a generic body. If the Redis rate-limit store is unavailable, these endpoints fail closed with HTTP 503 and a short `Retry-After`.

## Public exposure matrix

The following are the complete intentionally unauthenticated method/path pairs. No other route is public. **Public baseline** means unauthenticated access, active-row filtering, parent/tournament binding checks, minimized response fields, and no distributed rate limit unless the row says otherwise.

| Method | Path | Reason and decision owner | Data exposed or effect | Abuse controls |
| --- | --- | --- | --- | --- |
| GET | `/` | API service banner; owned by #6 operations | Static service name only | Read-only static response; no rate-limit class |
| POST | `/auth/login` | Credential authentication; owned by #1 / DG-13 | On success, a JWT and current user profile; unknown emails and wrong passwords use the same generic error | `login` rate-limit class; generic credential errors; dummy bcrypt verification for unknown accounts |
| POST | `/auth/register` | Public self-registration compatibility surface; DG-01 deferred, [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) | No user is created; current policy always returns forbidden | `registration` rate-limit class; fail-closed disabled handler |
| POST | `/auth/logout` | Semantic client logout contract; owned by #1 / DG-12 | No server-side token revocation; clients must discard the token | `logout` rate-limit class; response does not depend on whether a token is supplied |
| GET | `/health` | Legacy-compatible process liveness probe; owned by #6 operations | `{"status":"ok"}` only | Public baseline without database dependency details; no rate-limit class |
| GET | `/health/live` | Process liveness probe; owned by #6 operations | `{"status":"ok"}` only | Public baseline without database dependency details; no rate-limit class |
| GET | `/health/ready` | PostgreSQL connectivity readiness probe; owned by #6 operations | `{"status":"ok"}` or `{"status":"unavailable"}` only | Public baseline; raw errors, connection strings, SQL, and credentials are omitted; no rate-limit class |
| GET | `/public/tournaments/{tournament_id}` | Viewer tournament detail; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Tournament `id`, `name`, `started_at`, `ended_at`, `status` | Public baseline |
| GET | `/public/tournaments/{tournament_id}/communities` | Viewer community display names; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Community `id`, `name` | Public baseline; page/search inputs only |
| GET | `/public/tournaments/{tournament_id}/courts` | Viewer court display names; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Court `id`, `name` | Public baseline; page/search inputs only |
| GET | `/public/tournaments/{tournament_id}/players` | Viewer player display data; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Player `id`, `tournament_id`, `name`, community display data; no phone, registration state, or administrative metadata | Public baseline; page/search/community filters only |
| GET | `/public/tournaments/{tournament_id}/player-pairs` | Viewer pair display data; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Pair `id`, `tournament_id`, status, and player names/communities; no notes, registration state, or administrative metadata | Public baseline; page/search/community filters only |
| GET | `/public/tournaments/{tournament_id}/groups` | Viewer group display data; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Group `id`, `name`, members, pair IDs, player names/communities | Public baseline; page/search inputs only |
| GET | `/public/tournaments/{tournament_id}/phases` | Viewer phase schedule organization; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Phase `id`, `name`, `sequence`, `phase_type` | Public baseline; page/search inputs only |
| GET | `/public/phases/{phase_id}/rounds` | Viewer round schedule organization; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Round `id`, parent phase `id`/`name`, `name`, `sequence` | Public baseline; parent phase and tournament must be active |
| GET | `/public/tournaments/{tournament_id}/matches` | Public match schedule and scores; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Match schedule/score/status, round, court, pair, player, and community display data; no administrative timestamps or free-text walkover reasons | Public baseline; validated filters; invalid match status returns 400 rather than widening results |
| GET | `/public/tournaments/{tournament_id}/matches/{id}` | Public match detail; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Same minimized match display data as the list endpoint | Public baseline; match must belong to the path tournament |
| GET | `/public/tournaments/{tournament_id}/groups/{group_id}/standings` | Viewer standings for one group; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Standing row IDs, pair/group IDs, match counts, points for/against/difference, position, tiebreak method | Public baseline; group must belong to the path tournament |
| GET | `/public/tournaments/{tournament_id}/groups/standings` | Viewer standings for all groups; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Active group ID/name plus the same minimized standing rows | Public baseline |
| GET | `/public/tournaments/{tournament_id}/second-place-rankings` | Viewer second-place advancement display; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02) | Pair/group IDs, group name, rank, advancement, player names/communities | Public baseline; administrative generation remains protected |
| GET | `/public/tournaments/{tournament_id}/player-registrations/{player_id}` | QR check-in player detail; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02), token pending in #92 | Player `id`, `name`, nullable community name, tournament `id`/`name`, registration state and timestamp | Public baseline plus player-to-tournament binding; no distributed rate-limit class currently applies to this read |
| POST | `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | QR self-registration mutation; [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) (DG-02), token pending in #92; rate limit per DG-13 | Writes one registration; response contains player ID, tournament ID, and registration timestamp only | Public baseline plus player-to-tournament binding, duplicate registration rejection, optional `device_info` limited to 512 bytes with oversize input rejected and never echoed, and the `qr-registration` rate-limit class |

## Canonical endpoint × policy matrix

This table covers every route currently mounted by `build_app`. Method rows are combined only when every method in the row has the same policy. `—` means no minimized public variant or no endpoint-specific distributed rate-limit class.

| Method(s) | Path | Auth | Role / object policy | Public minimized variant | Rate limit |
| --- | --- | --- | --- | --- | --- |
| GET | `/` | No | None | — | — |
| POST | `/auth/login` | No | None | — | `login` |
| POST | `/auth/register` | No | None; currently disabled and returns forbidden | — | `registration` |
| POST | `/auth/logout` | No | None; semantic client logout only | — | `logout` |
| GET | `/auth/profile` | Yes | Any authenticated non-deleted user | — | — |
| GET | `/health` | No | None | — | — |
| GET | `/health/live` | No | None | — | — |
| GET | `/health/ready` | No | None | — | — |
| GET | `/public/tournaments/{tournament_id}` | No | None | Self: minimized public tournament detail | — |
| GET | `/public/tournaments/{tournament_id}/communities` | No | None | Self: minimized public community list | — |
| GET | `/public/tournaments/{tournament_id}/courts` | No | None | Self: minimized public court list | — |
| GET | `/public/tournaments/{tournament_id}/players` | No | None | Self: minimized public player list | — |
| GET | `/public/tournaments/{tournament_id}/player-pairs` | No | None | Self: minimized public pair list | — |
| GET | `/public/tournaments/{tournament_id}/groups` | No | None | Self: minimized public group list | — |
| GET | `/public/tournaments/{tournament_id}/phases` | No | None | Self: minimized public phase list | — |
| GET | `/public/phases/{phase_id}/rounds` | No | None | Self: minimized public round list | — |
| GET | `/public/tournaments/{tournament_id}/matches` | No | None | Self: minimized public match list | — |
| GET | `/public/tournaments/{tournament_id}/matches/{id}` | No | None | Self: minimized public match detail | — |
| GET | `/public/tournaments/{tournament_id}/groups/{group_id}/standings` | No | None | Self: minimized public standings | — |
| GET | `/public/tournaments/{tournament_id}/groups/standings` | No | None | Self: minimized public standings | — |
| GET | `/public/tournaments/{tournament_id}/second-place-rankings` | No | None | Self: minimized public rankings | — |
| GET | `/public/tournaments/{tournament_id}/player-registrations/{player_id}` | No | None | Self: minimized QR player detail | — |
| POST | `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | No | None | Self: minimized QR registration response | `qr-registration` |
| POST, GET | `/users` | Yes | superadmin | — | — |
| GET, PUT, DELETE | `/users/{id}` | Yes | superadmin | — | — |
| POST | `/users/{id}/restore` | Yes | superadmin | — | — |
| GET | `/roles` | Yes | superadmin | — | — |
| GET | `/transaction-types` | Yes | admin+superadmin; reference data | — | — |
| GET | `/transaction-types/{id}` | Yes | admin+superadmin; reference data | — | — |
| GET | `/tournaments` | Yes | admin+superadmin; assigned tournaments only for admins | — | — |
| POST | `/tournaments` | Yes | superadmin | — | — |
| GET | `/tournaments/{id}` | Yes | admin+superadmin; tournament scope | `/public/tournaments/{tournament_id}` | — |
| PUT, DELETE | `/tournaments/{id}` | Yes | superadmin | — | — |
| POST | `/tournaments/{id}/restore` | Yes | superadmin | — | — |
| GET, POST | `/tournaments/{tournament_id}/communities` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/communities` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/communities/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/communities/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/courts` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/courts` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/courts/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/courts/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/groups` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/groups` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/groups/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/groups/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/phases` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/phases` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/phases/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/phases/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/phases/{phase_id}/rounds` | Yes | admin+superadmin; tournament derived from parent phase | GET only: `/public/phases/{phase_id}/rounds` | — |
| GET, PUT, DELETE | `/phases/{phase_id}/rounds/{id}` | Yes | admin+superadmin; tournament derived from parent phase | — | — |
| POST | `/phases/{phase_id}/rounds/{id}/restore` | Yes | admin+superadmin; tournament derived from parent phase | — | — |
| GET, POST | `/tournaments/{tournament_id}/players` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/players` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/players/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/players/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/player-pairs` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/player-pairs` | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/player-pairs/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/player-pairs/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/player-registrations` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/player-registrations/{player_id}` | Yes | admin+superadmin; tournament scope | `/public/tournaments/{tournament_id}/player-registrations/{player_id}` | — |
| POST, DELETE | `/tournaments/{tournament_id}/player-registrations/{player_id}/register` | Yes | admin+superadmin; tournament scope | POST only: `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | — |
| GET | `/tournaments/{tournament_id}/player-registrations/summary` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/matches` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/matches` | — |
| GET, PATCH | `/tournaments/{tournament_id}/matches/{id}` | Yes | admin+superadmin; tournament scope | GET only: `/public/tournaments/{tournament_id}/matches/{id}` | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/seed` | Yes | admin+superadmin; tournament scope | — | — |
| DELETE | `/tournaments/{tournament_id}/matches/{id}/seed/a` | Yes | admin+superadmin; tournament scope | — | — |
| DELETE | `/tournaments/{tournament_id}/matches/{id}/seed/b` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/start` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/complete` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/walkover` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/correct-score` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/reset` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/matches/{id}/clear-schedule` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/brackets/generate` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/groups/{group_id}/standings` | Yes | admin+superadmin; tournament scope | `/public/tournaments/{tournament_id}/groups/{group_id}/standings` | — |
| GET | `/tournaments/{tournament_id}/groups/standings` | Yes | admin+superadmin; tournament scope | `/public/tournaments/{tournament_id}/groups/standings` | — |
| GET | `/tournaments/{tournament_id}/second-place-rankings` | Yes | admin+superadmin; tournament scope | `/public/tournaments/{tournament_id}/second-place-rankings` | — |
| POST | `/tournaments/{tournament_id}/second-place-rankings/generate` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/transactions` | Yes | admin+superadmin; tournament scope | — | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/transactions/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/transactions/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/prize-ranks` | Yes | admin+superadmin; tournament scope | — | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/prize-ranks/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/prize-ranks/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/prize-ranks/{id}/mark-paid` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/prize-ranks/{id}/void-payout` | Yes | admin+superadmin; tournament scope | — | — |
| GET, POST | `/tournaments/{tournament_id}/prize-configs` | Yes | admin+superadmin; tournament scope | — | — |
| GET, PUT, DELETE | `/tournaments/{tournament_id}/prize-configs/{id}` | Yes | admin+superadmin; tournament scope | — | — |
| POST | `/tournaments/{tournament_id}/prize-configs/{id}/restore` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/players/{player_id}/outstanding` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/players/{player_id}/receipts` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/players/{player_id}/summary` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/communities/{community_id}/outstanding` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/communities/{community_id}/receipts` | Yes | admin+superadmin; tournament scope | — | — |
| GET | `/tournaments/{tournament_id}/billing/communities/{community_id}/summary` | Yes | admin+superadmin; tournament scope | — | — |

## Audit conclusions

- Exactly 22 unauthenticated method/path pairs are mounted: the root banner, three authentication compatibility endpoints, three health probes, fourteen public viewer/QR reads, and one public QR registration mutation.
- Every administrative mutation is behind authentication and role middleware. Tournament-scoped administrative reads and mutations additionally use service-layer tournament assignment and resource-binding checks.
- The only public mutation outside authentication is QR self-registration. It is rate limited, minimized, attributed to the player, and bound to the tournament/player path pair.
- `GET /tournaments/{tournament_id}/second-place-rankings` is not public in its administrative form. The intentional public exposure is the minimized `/public/tournaments/{tournament_id}/second-place-rankings` variant.
- The unprefixed QR player-detail and staff-registration endpoints are protected administrative paths. The intentional unauthenticated exposures are the minimized `/public/tournaments/{tournament_id}/player-registrations/{player_id}` read and `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register` mutation.
- Financial transactions, billing, prize ranks, prize configuration, users, roles, transaction types, registration summaries, registration deletion, bracket generation, and match mutations have no public variant.
- The QR player-detail read currently has no distributed rate-limit class. That is documented as current behavior; adding or changing a limit is a behavior/policy change outside this audit-only slice.
- Billing routes are mounted only through `src/api/router.rs` and `build_app`. The former orphaned `src/api/routes/billing_routes.rs` pre-refactor file has been removed; it was never declared in `src/api/mod.rs` or compiled into the canonical route surface. The billing rows above are the actual mounted routes.
- Application/domain errors generally use `{"message": "...", "error": {}}`, but malformed JSON handled by Axum's raw `Json` extractor in match mutation and bracket-generation handlers currently returns framework HTTP 422 plain-text rejections. Most other resource handlers use `JsonExtractor` and map malformed/missing required JSON fields to HTTP 400 in the application error envelope. That extractor split is recorded as current compatibility behavior, not silently changed by this audit.
