# API Endpoints

Legend:

- `R` = Required field
- `O` = Optional field
- Query params with defaults are marked as `(default: X)`

## Canonical policy matrix

The [Endpoint Policy Matrix](endpoint_policy_matrix.md) is the canonical inventory of mounted routes, authentication requirements, roles, tournament-scoped object policy, minimized public variants, and rate-limit classes. This document provides the request/response reference and must agree with that matrix.

## Tournament-scoped authorization

Unless an endpoint is explicitly documented as public, endpoints marked for admins follow these rules:

- Superadmins may access every tournament.
- Admins may access only tournaments to which they are assigned in `tournament_admins`; a broad `admin` role alone is not sufficient.
- Viewers have no access to transactions, billing, or prize-rank data.
- For nested routes, the `{tournament_id}` in the path must match the tournament that owns the nested resource. Callers without access to the path tournament receive `403 Forbidden` before resource lookup. On direct nested resource routes, a missing resource and a resource owned by another tournament both return `404 Not Found` so resource existence is not disclosed. Public nested detail routes and the `/public` QR player detail/registration paths use the same missing-versus-cross-tournament `404` behavior.
- Routes that do not include a tournament ID derive the effective tournament from their parent resource before applying the same authorization policy.
- Tournament-scoped IDs supplied in request bodies (for example players, communities, pairs, rounds, courts, phases, or matches) must belong to the same effective tournament. Cross-tournament references are rejected before any mutation.

## Soft-delete visibility and restore behavior

The per-resource reference (detail, enrichment, parent/child visibility, and uniqueness interaction) is [Soft-Delete Visibility Rules](soft_delete_visibility.md). This section summarizes the cross-cutting contract.

Administrative list endpoints that document `include_deleted` apply the same visibility filter to both the returned page and the `total` count. The default is `include_deleted=false`; public endpoints always behave as if it were false. Soft deletion is a visibility state rather than a cascading timestamp copy: child rows remain bound to their original tournament and may retain administrative audit visibility when `include_deleted=true`, while public and active operational queries omit deleted rows.

Delete and restore operations are state-aware:

- Deleting an already-deleted row returns `409 Conflict` rather than silently succeeding or reporting `404`.
- Restoring a row that is not deleted returns a distinct `409 Conflict`.
- Restores first validate tournament access and path/resource tournament binding, then mutate. Failed authorization or binding checks leave `deleted_at` unchanged.
- Restoring a row must satisfy the live-row uniqueness rules. If another live row now occupies the same unique identity, the database rejects the restore instead of replacing or hiding either row.
- Tournament restore is superadmin-only. User restore is superadmin-only through the user-management route surface. Tournament-scoped resources use the same admin/superadmin assignment rules as their other mutations.
- Transaction restore undoes only the soft-deleted visibility state; it does not alter amounts or payment allocations. Prize-rank restore keeps rank and pair but refreshes the stored, system-calculated amounts.

## Success status and response compatibility

[ADR-0005](adr/0005-preserve-http-200-success-compatibility.md) is the binding DG-22 compatibility policy for the current unversioned API. Successful create, update, delete, restore, generation, and state-transition endpoints return HTTP 200. They must not be changed ad hoc to HTTP 201, HTTP 204, or endpoint-specific hybrids; any future migration requires a deliberate versioning/compatibility/communication plan and a superseding ADR.

Representative compatibility audit examples:

| Operation | Current success behavior |
| --- | --- |
| `POST /tournaments` | HTTP 200; standard envelope with `TournamentDto` in `data` |
| `DELETE /tournaments/{id}` | HTTP 200; standard envelope with `{}` in `data` |
| `POST /tournaments/{id}/restore` | HTTP 200; standard envelope with `TournamentDto` in `data` |
| `POST /tournaments/{tournament_id}/groups` | HTTP 200; standard envelope with `GroupDto` in `data` |
| `DELETE /tournaments/{tournament_id}/groups/{id}` | HTTP 200; standard envelope with `{}` in `data` |
| `POST /tournaments/{tournament_id}/matches/{id}/complete` | HTTP 200; standard envelope with flat `MatchListDto` in `data` |
| `POST /tournaments/{tournament_id}/brackets/generate` | HTTP 200; endpoint-specific unenveloped `GeneratedBracketDto` body |
| `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | HTTP 200; standard envelope with `PublicRegistrationDto` in `data` |
| `GET /health/ready` | HTTP 200 when PostgreSQL is reachable, HTTP 503 otherwise; endpoint-specific status body |

Most CRUD endpoints use the `SuccessResponse` envelope:

```json
{
  "message": "Human-readable success message",
  "data": {}
}
```

For those endpoints, list `data` contains `items`, `total`, `page`, and `limit`; create/update/restore/action responses place their resource or action payload in `data`; successful soft deletes use HTTP 200 with an empty object in `data`, not HTTP 204 or an empty body. Unless an exception is documented, when an endpoint section names a plain DTO, `ListResponse<T>`, or array type, the type and example describe the `data` payload inside this envelope rather than the complete body. Billing response types ending in `Response` are complete endpoint-specific bodies, bracket generation returns `GeneratedBracketDto` without the standard envelope, and root and health responses are documented literally in their sections. Error statuses and error shapes are separate concerns and are not frozen by this success-status policy.

For all paginated list endpoints that use this `ListResponse` shape, paging query values are clamped rather than rejected: `page` below 1 becomes 1, and `page_size` is kept between 1 and 100. The response `page` and `limit` report these effective values, not the raw request.

Application/domain errors generally use the current error envelope `{"message": "...", "error": {}}`. The audit did identify one framework-level compatibility split in current behavior: most resource handlers use `JsonExtractor`, so malformed or missing required JSON fields are mapped to HTTP 400 in that envelope, while the match mutation and bracket-generation handlers use Axum's raw `Json` extractor and therefore return Axum's HTTP 422 plain-text rejection before application error mapping. This audit records that discrepancy without changing it; unifying extractor behavior or error semantics is a deliberate compatibility decision outside ADR-0005's success-status invariant.

---

## Public viewer and QR surface

The viewer and QR endpoints under the `/public` prefix are intentionally available without authentication and expose the minimum schedule and QR-check-in data needed by the viewer application. The `/` root banner, unauthenticated `/auth/login`, `/auth/logout`, and disabled `/auth/register` endpoints, and the operational health endpoints in the matrix are also intentionally exposed without authentication. The remaining unprefixed resource endpoints remain the administrative API: they require authentication, enforce tournament assignment where applicable, and retain the full administrative response shape.

Public responses follow these rules:

- Soft-deleted rows are never returned. `include_deleted=true` has no effect on public endpoints. Public child routes return `404` when their parent tournament is soft-deleted. Soft-deleted related display data is suppressed rather than exposed: rows that cannot be rendered without active embedded relations are omitted (for example matches below deleted rounds/phases, player pairs or rankings with deleted members/communities, and deleted group members); nullable embedded match court/group/pair objects serialize as `null` when their active display data cannot be resolved; and public player community labels can fall back to `"Unknown"` without exposing a deleted community name.
- Player phone numbers, broad-list registration/check-in state, administrative notes, tournament financial fields, creator metadata, and creation/update/deletion timestamps are omitted unless explicitly listed below. QR detail and QR registration responses are the only public places that expose registration state.
- Match responses retain schedule, score, pairing, court, group, player, and community display data needed by the viewer, but omit administrative timestamps and free-text walkover reasons.
- QR registration always records `registered_by` as `self` (`RegisteredBy::Player`), even if the request happens to include a token. Staff attribution is available only on the protected unprefixed registration endpoint after tournament access has been verified.
- Public registration responses omit `registered_by` and do not echo `device_info`.
- Authentication mutations, bracket generation, match mutations, transactions, billing, prize ranks, registration deletion, summaries, and administrative list/detail endpoints are not exposed under `/public`.

### Public endpoint inventory and input matrix

| Endpoint | Method | Purpose | Accepted inputs |
| --- | --- | --- | --- |
| `/` | GET | API root banner | None |
| `/auth/login` | POST | Credential authentication | Required JSON body: `email`, `password` |
| `/auth/register` | POST | Disabled public self-registration | No request body is used |
| `/auth/logout` | POST | Semantic client logout | No request body |
| `/health` | GET | Legacy-compatible process liveness | None |
| `/health/live` | GET | Process liveness | None |
| `/health/ready` | GET | PostgreSQL connectivity readiness | None |
| `/public/tournaments/{tournament_id}` | GET | Minimized tournament detail | Path IDs only |
| `/public/tournaments/{tournament_id}/communities` | GET | Active community list | `page`, `page_size`, `search` |
| `/public/tournaments/{tournament_id}/courts` | GET | Active court list | `page`, `page_size`, `search` |
| `/public/tournaments/{tournament_id}/players` | GET | Active player list without phone, registration state, or admin metadata | `page`, `page_size`, `search`, `community_id` |
| `/public/tournaments/{tournament_id}/player-pairs` | GET | Active pair list without notes, registration state, or admin metadata | `page`, `page_size`, `search`, `community_id` |
| `/public/tournaments/{tournament_id}/groups` | GET | Active groups and member display data | `page`, `page_size`, `search` |
| `/public/tournaments/{tournament_id}/phases` | GET | Active phases | `page`, `page_size`, `search` |
| `/public/phases/{phase_id}/rounds` | GET | Active rounds for a parent phase | `page`, `page_size`, `search` |
| `/public/tournaments/{tournament_id}/matches` | GET | Public match schedule and scores | `page`, `page_size`, `phase_id`, `round_id`, `status`, `court_id`, `pair_id`, `player_id`, `community_id`, `date` |
| `/public/tournaments/{tournament_id}/matches/{id}` | GET | Public match detail | Path IDs only |
| `/public/tournaments/{tournament_id}/groups/{group_id}/standings` | GET | Standings for one active group | Path IDs only |
| `/public/tournaments/{tournament_id}/groups/standings` | GET | All active group standings | Path IDs only |
| `/public/tournaments/{tournament_id}/second-place-rankings` | GET | Minimized second-place ranking display data | Path IDs only |
| `/public/tournaments/{tournament_id}/player-registrations/{player_id}` | GET | QR player detail | Path IDs only |
| `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | POST | QR self-registration | Optional JSON body: `device_info` (over 512 bytes rejected) |

The same query parameter names are validated as on their administrative counterparts, but `include_deleted` is deliberately ignored by the public implementation. Unknown filters never broaden the tournament scope.

### Public response shapes

Unless stated otherwise, the shapes below describe the `data` payload inside the standard success envelope. Paginated list `data` is `{"items": [...], "total": 0, "page": 1, "limit": 10}` with `items` using the listed shape.

- `GET /public/tournaments/{tournament_id}` returns `{id, name, started_at, ended_at, status}`.
- Community list items are `{id, name}`.
- Court list items are `{id, name}`.
- Player list items are `{id, tournament_id, community: {id, name}, name}`.
- Player-pair list items are `{id, tournament_id, player1, player2, status}`. Each player reference is `{id, name, community: {id, name}}`.
- Group list items are `{id, name, members}`. Each member is `{id, pair_id, player1, player2}`, and each group member player reference is `{id, name, community}` where `community` is a display-name string.
- Phase list items are `{id, name, sequence, phase_type}`.
- Round list items are `{id, phase: {id, name}, name, sequence}`.
- Match list items and match detail use `{id, tournament_id, round_id: {id, name}, pair_a, pair_b, winner_id, loser_id, winner_score, loser_score, next_match_id, next_match_slot, court, points_to_win, shuttles_used, scheduled_at, started_at, completed_at, status}`. `pair_a` and `pair_b` are nullable; when present they are `{id, player_1, player_2, group}` with nullable player references. Player references are `{id, name, community}` where `community` is nullable `{id, name}`; `group` is nullable `{id, name}`; `court` is nullable `{id, name}`. Public matches omit `created_at`, `updated_at`, and `walkover_reason`.
- Single-group standings `data` is an array of `{id, group_id, pair_id, matches_played, wins, losses, pf, pa, pd, position, tiebreak_method}`.
- All-group standings `data` is an array of `{group_id, group_name, standings}`, where each `standings` row uses the single-group standing shape above.
- Public second-place ranking rows, QR player detail, and QR registration responses are documented in their endpoint sections below.

Operational health endpoints are intentionally unauthenticated so load balancers and orchestrators can probe the service. `GET /health` is the compatibility alias for process liveness, and `GET /health/live` has the same liveness semantics: both return HTTP 200 with `{"status":"ok"}` whenever the process can answer, without checking external dependencies. `GET /health/ready` performs a lightweight PostgreSQL connectivity check; it returns HTTP 200 with `{"status":"ok"}` when the database is reachable and HTTP 503 with `{"status":"unavailable"}` otherwise. Health responses intentionally omit raw errors, connection strings, credentials, SQL, and other internal dependency details. Health endpoints are not subject to the distributed rate limits listed below.

---

## Browser access and abuse controls

Browser CORS access is controlled by `CORS_ALLOWED_ORIGINS`. When unset, no origin receives approving CORS headers. Exact `http`/`https` origins are matched after normalization; wildcard origins are valid only outside production and are never combined with credentials. CORS does not replace authorization or rate limiting: disallowed browser origins are not blocked server-side, but browsers do not receive permission headers.

The following public mutation endpoints use Redis-backed distributed sliding-window rate limits shared across application instances:

| Endpoint | Default dimensions |
| --- | --- |
| `POST /auth/login` | 5/minute per email+IP and 30/minute per IP |
| `POST /auth/logout` | 60/minute per IP |
| `POST /auth/register` | 10/minute per IP |
| `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register` | 10/minute per player+IP and 60/minute per IP |

A limited request returns HTTP 429 with a generic `Too many requests` body and a `Retry-After` header. The response intentionally does not identify which dimension was exhausted or whether the requested account/player exists. If the Redis rate-limit store is unavailable, these endpoints fail closed with HTTP 503 and a short `Retry-After` rather than bypassing abuse controls. Client IP identity comes from the direct socket peer unless `RATE_LIMIT_TRUST_PROXY_HEADERS=true` is explicitly configured for a trusted proxy that overwrites forwarding headers. Rate-limit identities are stored only as keyed HMAC-SHA256 values, never as raw emails, IP addresses, or player IDs.

---

## Authentication

Protected endpoints validate the JWT signature and expiry, then load the current non-soft-deleted user and role assignments before authorization. Token email/role claims are login-time snapshots and are replaced with fresh database state. User deletion, demotion, and promotion therefore take effect on the next protected request. Access tokens expire 24 hours after login. Logout is semantic/client-side only and does not revoke a copied token before expiry.

### `POST /auth/login` - User login (public)

Rate limited to 5 requests/minute per email+IP and 30 requests/minute per IP by default. Unknown emails and wrong passwords return the same generic `Invalid credentials` response; the server performs dummy bcrypt verification for unknown emails to reduce login timing oracles. The response never reveals whether the email account exists.

**Request Payload:**

```json
{
  "email": "string (R)",
  "password": "string (R)"
}
```

**Response:** `LoginResponseDto`

```json
{
  "token": "string",
  "user": {
    "id": "uuid",
    "name": "string",
    "email": "string",
    "roles": ["string"],
    "created_at": "datetime",
    "updated_at": "datetime"
  }
}
```

---

### `POST /auth/register` - User registration (disabled)

Public self-registration is disabled. This endpoint returns `403 Forbidden` and does not create a user. It is rate limited to 10 requests/minute per IP by default. Superadmins create accounts through `POST /users`; the first superadmin is bootstrapped with the documented `seed_superadmin` command.

---

### `POST /auth/logout` - User logout (public)

Rate limited to 60 requests/minute per IP by default.

Logout is a semantic client contract: clients must discard the access token. The server does not revoke the token, so a copied token can remain valid until its 24-hour expiry. User deletion and role demotion still take effect immediately because protected requests reload current authentication state.

**Response:** Success message

---

### `GET /auth/profile` - Get user profile (authenticated)

**Response:** `UserProfileDto`

```json
{
  "id": "uuid",
  "name": "string",
  "email": "string",
  "roles": ["string"],
  "created_at": "datetime",
  "updated_at": "datetime"
}
```

---

## Users

### `GET /users` - List users (authenticated, superadmin only)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name/email
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<UserDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "name": "string",
      "email": "string",
      "roles": ["string"],
      "tournament_ids": ["uuid"],
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime | null"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

`UserDto` includes `deleted_at` on every user response (list, get, create, update, restore). It is `null` for active users; with `include_deleted=true` it identifies soft-deleted users, and a restored user returns `deleted_at: null`.

---

### `POST /users` - Create user (authenticated, superadmin only)

**Request Payload:**

```json
{
  "name": "string (R)",
  "email": "string (R)",
  "password": "string (R)",
  "role_id": "number (R)",
  "tournament_ids": ["uuid (O)"]
}
```

`password` must contain at least 12 characters and must not be whitespace-only. Validation errors do not echo the submitted password.

User creation is atomic: if role or tournament-admin assignment fails, no partial user or assignment rows remain.

**Response:** `UserDto`

---

### `GET /users/{id}` - Get user by ID (authenticated, superadmin only)

**Response:** `UserDto`

---

### `PUT /users/{id}` - Update user (authenticated, superadmin only)

**Request Payload:**

```json
{
  "name": "string (O)",
  "email": "string (O)",
  "role_id": "number (O)",
  "tournament_ids": ["uuid (O)"]
}
```

When `role_id` or `tournament_ids` is supplied, user-field updates and assignment replacement are atomic. A failure preserves the prior user, role, and tournament-admin state.

**Response:** `UserDto`

---

### `DELETE /users/{id}` - Soft delete user (authenticated, superadmin only)

**Response:** Success message

---

### `POST /users/{id}/restore` - Restore deleted user (authenticated, superadmin only)

**Response:** `UserDto`

---

## Roles

### `GET /roles` - List roles (authenticated, superadmin only)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O)

**Response:** `ListResponse<RoleListDto>`

```json
{
  "items": [
    {
      "id": 0,
      "name": "string"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

## Transaction Types

### `GET /transaction-types` - List transaction types (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O)

**Response:** `ListResponse<TransactionTypeDto>`

```json
{
  "items": [
    {
      "id": 0,
      "name": "string"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `GET /transaction-types/{id}` - Get transaction type by ID (authenticated, admin and superadmin)

**Response:** `TransactionTypeDto`

```json
{
  "id": 0,
  "name": "string"
}
```

---

## Tournaments

### `GET /tournaments` - List tournaments (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<TournamentDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "name": "string",
      "started_at": "date",
      "ended_at": "date",
      "registration_fee": 0,
      "shuttle_deposit": 0,
      "shuttle_price": 0,
      "status": "string",
      "created_by": "uuid",
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments` - Create tournament (authenticated, superadmin only)

**Request Payload:**

```json
{
  "name": "string (R)",
  "started_at": "date (O)",
  "ended_at": "date (O)",
  "registration_fee": "number (O, default: 0)",
  "shuttle_deposit": "number (O, default: 0)",
  "shuttle_price": "number (O, default: 0)",
  "status": "string (O, default: 'draft')"
}
```

**Response:** `TournamentDto`

---

### `GET /tournaments/{id}` - Get tournament by ID (authenticated, admin and superadmin)

**Response:** `TournamentDto`

---

### `PUT /tournaments/{id}` - Update tournament (authenticated, superadmin only)

**Request Payload:**

```json
{
  "name": "string (O)",
  "started_at": "date (O, null to clear)",
  "ended_at": "date (O, null to clear)",
  "registration_fee": "number (O)",
  "shuttle_deposit": "number (O)",
  "shuttle_price": "number (O)",
  "status": "string (O)"
}
```

**Response:** `TournamentDto`

---

### `DELETE /tournaments/{id}` - Soft delete tournament (authenticated, superadmin only)

**Response:** Success message

---

### `POST /tournaments/{id}/restore` - Restore tournament (authenticated, superadmin only)

**Response:** `TournamentDto`

---

## Communities

### `GET /tournaments/{tournament_id}/communities` - List communities (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<CommunityDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "name": "string",
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/communities` - Create community (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (R)"
}
```

**Response:** `CommunityDto`

---

### `GET /tournaments/{tournament_id}/communities/{id}` - Get community by ID (authenticated, admin and superadmin)

**Response:** `CommunityDto`

---

### `PUT /tournaments/{tournament_id}/communities/{id}` - Update community (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (O)"
}
```

**Response:** `CommunityDto`

---

### `DELETE /tournaments/{tournament_id}/communities/{id}` - Soft delete community (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/communities/{id}/restore` - Restore deleted community (authenticated, admin and superadmin)

**Response:** `CommunityDto`

---

## Courts

### `GET /tournaments/{tournament_id}/courts` - List courts (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<CourtDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "name": "string",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/courts` - Create court (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (R)"
}
```

**Response:** `CourtDto`

---

### `GET /tournaments/{tournament_id}/courts/{id}` - Get court by ID (authenticated, admin and superadmin)

**Response:** `CourtDto`

---

### `PUT /tournaments/{tournament_id}/courts/{id}` - Update court (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (O)"
}
```

**Response:** `CourtDto`

---

### `DELETE /tournaments/{tournament_id}/courts/{id}` - Soft delete court (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/courts/{id}/restore` - Restore deleted court (authenticated, admin and superadmin)

**Response:** `CourtDto`

---

## Groups

### `GET /tournaments/{tournament_id}/groups` - List groups (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<GroupDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "name": "string",
      "members": [
        {
          "id": "uuid",
          "pair_id": "uuid",
          "player1": {
            "id": "uuid",
            "name": "string",
            "community": "string"
          },
          "player2": {
            "id": "uuid",
            "name": "string",
            "community": "string"
          }
        }
      ],
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/groups` - Create group (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (R) - 1-10 characters",
  "pair_ids": ["uuid (R) - non-empty, no duplicates"]
}
```

Group creation is atomic: if any member cannot be inserted, no partial group or member rows remain.

**Response:** `GroupDto`

---

### `GET /tournaments/{tournament_id}/groups/{id}` - Get group by ID (authenticated, admin and superadmin)

**Response:** `GroupDto`

---

### `PUT /tournaments/{tournament_id}/groups/{id}` - Update group (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (O) - 1-10 characters",
  "pair_ids": ["uuid (O) - if provided, replaces all existing members"]
}
```

Member replacement is atomic: if replacement fails, the prior group name and member list are preserved.

**Response:** `GroupDto`

---

### `DELETE /tournaments/{tournament_id}/groups/{id}` - Soft delete group (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/groups/{id}/restore` - Restore deleted group (authenticated, admin and superadmin)

**Response:** `GroupDto`

---

## Players

### `GET /tournaments/{tournament_id}/players` - List players (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)
- `community_id` - uuid (O) - Filter by community

**Response:** `ListResponse<PlayerDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "community": {
        "id": "uuid",
        "name": "string"
      },
      "name": "string",
      "phone": "string",
      "registration": {
        "registered": true,
        "registered_at": "datetime"
      },
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/players` - Create player (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "community_id": "uuid (R)",
  "name": "string (R)",
  "phone": "string (O)"
}
```

**Response:** `PlayerDto`

---

### `GET /tournaments/{tournament_id}/players/{id}` - Get player by ID (authenticated, admin and superadmin)

**Response:** `PlayerDto`

---

### `PUT /tournaments/{tournament_id}/players/{id}` - Update player (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "community_id": "uuid (O)",
  "name": "string (O)",
  "phone": "string (O)"
}
```

**Response:** `PlayerDto`

---

### `DELETE /tournaments/{tournament_id}/players/{id}` - Soft delete player (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/players/{id}/restore` - Restore deleted player (authenticated, admin and superadmin)

**Response:** `PlayerDto`

---

## Player Pairs

Player-pair member order is canonical rather than semantic: the API stores and returns the lower UUID as `player1_id` and the higher UUID as `player2_id`. Reversed input is normalized before writing, and only one live pair may exist for the same two players in a tournament.

### `GET /tournaments/{tournament_id}/player-pairs` - List player pairs (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by player name
- `include_deleted` - boolean (O, default: false)
- `community_id` - uuid (O) - Filter by community

**Response:** `ListResponse<PlayerPairDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "player1": {
        "id": "string",
        "name": "string",
        "registration": {
          "registered": true,
          "registered_at": "datetime"
        },
        "community": {
          "id": "uuid",
          "name": "string"
        }
      },
      "player2": {
        "id": "string",
        "name": "string",
        "registration": {
          "registered": true,
          "registered_at": "datetime"
        },
        "community": {
          "id": "uuid",
          "name": "string"
        }
      },
      "status": "active | disqualified",
      "notes": "string",
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/player-pairs` - Create player pair (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "player1_id": "uuid (R)",
  "player2_id": "uuid (R)",
  "status": "active | disqualified (R)",
  "notes": "string (O)"
}
```

**Response:** `PlayerPairDto`

---

### `GET /tournaments/{tournament_id}/player-pairs/{id}` - Get player pair by ID (authenticated, admin and superadmin)

**Response:** `PlayerPairDto`

---

### `PUT /tournaments/{tournament_id}/player-pairs/{id}` - Update player pair (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "player1_id": "uuid (O)",
  "player2_id": "uuid (O)",
  "status": "active | disqualified (O)",
  "notes": "string (O)"
}
```

**Response:** `PlayerPairDto`

---

### `DELETE /tournaments/{tournament_id}/player-pairs/{id}` - Soft delete player pair (authenticated, admin and superadmin)

Deleting a pair withdraws it from standing calculations and clears the pair's stored standing `position` and `tiebreak_method`. Positions are recalculated from active standings rather than automatically restored later.

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/player-pairs/{id}/restore` - Restore deleted player pair (authenticated, admin and superadmin)

Restore fails if another live pair already uses the same canonical player pair in the tournament.

**Response:** `PlayerPairDto`

---

## Phases

### `GET /tournaments/{tournament_id}/phases` - List phases (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<PhaseDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "phase_type": "group | playoff | knockout",
      "name": "string",
      "sequence": 0,
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime",
      "second_place_slots": "number | null"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

`PhaseDto` includes `second_place_slots` on every phase response (list, get, create, update, restore). Create does not accept the field, so the create response is `null`. It becomes non-null when a `PUT` successfully sets it to a non-negative number or when `POST /tournaments/{tournament_id}/brackets/generate` writes the generation request's required value to the phase. On `PUT`, omitting the field and sending explicit `null` have the same effect: the stored value is preserved. Consequently, once non-null, the API cannot clear the value back to `null`.

---

### `POST /tournaments/{tournament_id}/phases` - Create phase (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "phase_type": "group | playoff | knockout (R)",
  "name": "string (R)",
  "sequence": "number (R)"
}
```

**Response:** `PhaseDto`

---

### `GET /tournaments/{tournament_id}/phases/{id}` - Get phase by ID (authenticated, admin and superadmin)

**Response:** `PhaseDto`

---

### `PUT /tournaments/{tournament_id}/phases/{id}` - Update phase (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "phase_type": "group | playoff | knockout (O)",
  "name": "string (O)",
  "sequence": "number (O)",
  "second_place_slots": "number | null (O; omission or null preserves the stored value)"
}
```

**Response:** `PhaseDto`

---

### `DELETE /tournaments/{tournament_id}/phases/{id}` - Soft delete phase (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/phases/{id}/restore` - Restore deleted phase (authenticated, admin and superadmin)

**Response:** `PhaseDto`

---

## Rounds

### `GET /phases/{phase_id}/rounds` - List rounds (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<RoundDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "phase": {
        "id": "uuid",
        "name": "string"
      },
      "name": "string",
      "sequence": 0,
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /phases/{phase_id}/rounds` - Create round (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (R)",
  "sequence": "number (R)"
}
```

**Response:** `RoundDto`

---

### `GET /phases/{phase_id}/rounds/{id}` - Get round by ID (authenticated, admin and superadmin)

**Response:** `RoundDto`

---

### `PUT /phases/{phase_id}/rounds/{id}` - Update round (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "name": "string (O)",
  "sequence": "number (O)"
}
```

**Response:** `RoundDto`

---

### `DELETE /phases/{phase_id}/rounds/{id}` - Soft delete round (authenticated, admin and superadmin)

**Response:** Success message

---

### `POST /phases/{phase_id}/rounds/{id}/restore` - Restore deleted round (authenticated, admin and superadmin)

**Response:** `RoundDto`

---

## Player Registration

### `GET /public/tournaments/{tournament_id}/player-registrations/{player_id}` - Get QR tournament player (public)

**Response:** `TournamentPlayerDetailDto`

```json
{
  "id": "uuid",
  "name": "string",
  "community": "string | null",
  "tournament": {
    "id": "uuid",
    "name": "string"
  },
  "registration": {
    "registered": true,
    "registered_at": "datetime"
  }
}
```

---

### `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register` - Register player through QR (public)

Public QR registrations always record `registered_by` as `self`, even when a token is supplied. The response deliberately omits attribution and device details. The endpoint is rate limited to 10 requests/minute per player+IP and 60 requests/minute per IP by default.

**Request Payload:**

```json
{
  "device_info": "string (O, maximum 512 bytes)"
}
```

**Response:** `PublicRegistrationDto`

```json
{
  "player_id": "uuid",
  "tournament_id": "uuid",
  "registered_at": "datetime"
}
```

---

### `GET /tournaments/{tournament_id}/player-registrations/{player_id}` - Get tournament player for staff (authenticated, assigned admin and superadmin)

Returns the same QR-friendly detail shape on the administrative path. The path tournament must own the player, and non-superadmin admins must be assigned to the tournament.

**Response:** `TournamentPlayerDetailDto`

---

### `POST /tournaments/{tournament_id}/player-registrations/{player_id}/register` - Register player as staff (authenticated, assigned admin and superadmin)

Creates a staff-attributed registration. Tournament access is verified before the mutation; only then does an assigned admin receive `admin` attribution or a superadmin receive `superadmin` attribution. Unassigned admins receive `403 Forbidden` and no registration is created.

**Request Payload:**

```json
{
  "device_info": "string (O)"
}
```

**Response:** `RegistrationDto`

```json
{
  "player_id": "uuid",
  "tournament_id": "uuid",
  "registered_at": "datetime",
  "registered_by": "admin | superadmin",
  "device_info": "string"
}
```

---

### `GET /tournaments/{tournament_id}/player-registrations` - List tournament players (authenticated, assigned admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Search by name
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<TournamentPlayerDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "name": "string",
      "community": "string",
      "registration": {
        "registered": true,
        "registered_at": "datetime"
      }
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register` - Delete registration (authenticated, assigned admin and superadmin)

**Response:** Success message

---

### `GET /tournaments/{tournament_id}/player-registrations/summary` - Get registration summary (authenticated, assigned admin and superadmin)

**Response:** `RegistrationSummaryDto`

```json
{
  "total_players": 0,
  "registered": 0,
  "unregistered": 0,
  "registration_rate": 0.0
}
```

---

## Matches

See [Match State Machine](match_state_machine.md) for lifecycle transitions, conservative score validation, reset limitations, correction policy, and decision-gated behavior.

Match list/detail reads use the nested `MatchDto` shape. Match create, update, seeding, unseed, start, complete, walkover, correction, reset, and clear-schedule mutations use the flat `MatchListDto` shape in the standard success envelope (correction adds `manual_prize_review_required`). Bracket generation uses the endpoint-specific unenveloped `GeneratedBracketDto` documented below.

### `GET /tournaments/{tournament_id}/matches` - List matches (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `phase_id` - uuid (O) - Filter by phase
- `round_id` - uuid (O) - Filter by round
- `status` - string (O) - Filter by status (`created`, `pending`, `ongoing`, `completed`, `walkover`)
- `court_id` - uuid (O) - Filter by court
- `pair_id` - uuid (O) - Filter by pair (either A or B)
- `player_id` - uuid (O) - Filter by player (any of the 4 positions)
- `community_id` - uuid (O) - Filter by community
- `date` - date (O) - Filter by scheduled date

**Response:** `ListResponse<MatchDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "round_id": {
        "id": "uuid",
        "name": "string"
      },
      "pair_a": {
        "id": "uuid",
        "player_1": {
          "id": "uuid",
          "name": "string",
          "community": {
            "id": "uuid",
            "name": "string"
          }
        },
        "player_2": {
          "id": "uuid",
          "name": "string",
          "community": {
            "id": "uuid",
            "name": "string"
          }
        },
        "group": {
          "id": "uuid",
          "name": "string"
        }
      },
      "pair_b": null,
      "winner_id": "uuid",
      "loser_id": "uuid",
      "winner_score": 0,
      "loser_score": 0,
      "next_match_id": "uuid",
      "next_match_slot": "string",
      "court": {
        "id": "uuid",
        "name": "string"
      },
      "points_to_win": 0,
      "shuttles_used": 0,
      "scheduled_at": "datetime",
      "started_at": "datetime",
      "completed_at": "datetime",
      "status": "string",
      "walkover_reason": "string",
      "created_at": "datetime",
      "updated_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `POST /tournaments/{tournament_id}/matches` - Create match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "round_id": "uuid (R)",
  "next_match_id": "uuid (O)",
  "next_match_slot": "string (O)",
  "pair_a_id": "uuid (O)",
  "pair_b_id": "uuid (O)",
  "court_id": "uuid (O)",
  "points_to_win": "number (O)",
  "scheduled_at": "datetime (O)",
  "shuttles_used": "number (O)"
}
```

**Response:** `MatchListDto`

```json
{
  "id": "uuid",
  "tournament_id": "uuid",
  "round_id": "uuid",
  "pair_a_id": "uuid",
  "pair_b_id": "uuid",
  "winner_id": "uuid",
  "loser_id": "uuid",
  "winner_score": 0,
  "loser_score": 0,
  "next_match_id": "uuid",
  "next_match_slot": "string",
  "court_id": "uuid",
  "points_to_win": 0,
  "shuttles_used": 0,
  "scheduled_at": "datetime",
  "started_at": "datetime",
  "completed_at": "datetime",
  "status": "string",
  "walkover_reason": "string",
  "player_a_id": "uuid",
  "player_a2_id": "uuid",
  "player_b_id": "uuid",
  "player_b2_id": "uuid",
  "community_a_id": "uuid",
  "community_b_id": "uuid",
  "created_at": "datetime",
  "updated_at": "datetime"
}
```

---

### `GET /tournaments/{tournament_id}/matches/{id}` - Get match by ID (authenticated, admin and superadmin)

**Response:** `MatchDto`

---

### `PATCH /tournaments/{tournament_id}/matches/{id}` - Update match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "court_id": "uuid (O)",
  "scheduled_at": "datetime (O)",
  "points_to_win": "number (O)",
  "shuttles_used": "number (O)"
}
```

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/seed` - Seed match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "pair_a_id": "uuid (O)",
  "pair_b_id": "uuid (O)"
}
```

**Response:** `MatchListDto`

---

### `DELETE /tournaments/{tournament_id}/matches/{id}/seed/a` - Unseed slot A (authenticated, admin and superadmin)

**Response:** `MatchListDto`

---

### `DELETE /tournaments/{tournament_id}/matches/{id}/seed/b` - Unseed slot B (authenticated, admin and superadmin)

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/start` - Start match (authenticated, admin and superadmin)

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/complete` - Complete match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "winner_id": "uuid (R)",
  "winner_score": "number (R)",
  "loser_score": "number (R)",
  "shuttles_used": "number (O, >= 0; omitting clears any previously stored value)"
}
```

Unlike walkover and correct-score, completion does not keep a previously stored shuttle count when `shuttles_used` is omitted; omitting it writes `null`.

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/walkover` - Walkover match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "winner_id": "uuid (R)",
  "walkover_reason": "string (R)",
  "shuttles_used": "number (O, >= 0; stored value is kept when omitted)"
}
```

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/correct-score` - Correct score of a completed match (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "winner_id": "uuid (R)",
  "winner_score": "number (R)",
  "loser_score": "number (R)",
  "shuttles_used": "number (O, >= 0; stored value is kept when omitted)"
}
```

**Response:** `MatchListDto` fields plus `manual_prize_review_required` (boolean). `true` means prize ranks should be reviewed by hand; they are never changed automatically.

---

### `POST /tournaments/{tournament_id}/matches/{id}/reset` - Reset match result fields (authenticated, admin and superadmin)

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/matches/{id}/clear-schedule` - Clear match schedule (authenticated, admin and superadmin)

**Response:** `MatchListDto`

---

### `POST /tournaments/{tournament_id}/brackets/generate` - Generate bracket (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "phase_id": "uuid (R)",
  "rounds": [
    {
      "name": "string (R)",
      "sequence": "number (R)",
      "match_count": "number (R)",
      "points_to_win": "number (R)"
    }
  ],
  "second_place_slots": "number (R)",
  "include_third_place_match": "boolean (R)"
}
```

On success, the request's `second_place_slots` value is stored on the target phase and appears in subsequent `PhaseDto` responses.

**Response:** HTTP 200 with `GeneratedBracketDto` as the complete response body (no standard success envelope)

```json
{
  "phase_id": "uuid",
  "rounds_created": 0,
  "matches_created": 0,
  "rounds": [
    {
      "id": "uuid",
      "name": "string",
      "sequence": 0,
      "matches": [
        {
          "id": "uuid",
          "next_match_id": "uuid",
          "next_match_slot": "string"
        }
      ]
    }
  ]
}
```

---

## Group Standings

### `GET /tournaments/{tournament_id}/groups/{group_id}/standings` - Get group standings (authenticated, admin and superadmin)

**Response:** `Array<GroupStandingDto>`

```json
[
  {
    "id": "uuid",
    "group_id": "uuid",
    "pair_id": "uuid",
    "matches_played": 0,
    "wins": 0,
    "losses": 0,
    "pf": 0,
    "pa": 0,
    "pd": 0,
    "position": 0,
    "tiebreak_method": "string",
    "updated_at": "datetime"
  }
]
```

---

### `GET /tournaments/{tournament_id}/groups/standings` - Get all group standings (authenticated, admin and superadmin)

**Response:** `Array<AllGroupStandingsDto>`

```json
[
  {
    "group_id": "uuid",
    "group_name": "string",
    "standings": [
      {
        "id": "uuid",
        "group_id": "uuid",
        "pair_id": "uuid",
        "matches_played": 0,
        "wins": 0,
        "losses": 0,
        "pf": 0,
        "pa": 0,
        "pd": 0,
        "position": 0,
        "tiebreak_method": "string",
        "updated_at": "datetime"
      }
    ]
  }
]
```

---

## Second Place Rankings

### `GET /public/tournaments/{tournament_id}/second-place-rankings` - Get public second place rankings (public)

Returns minimized ranking display data. Administrative row IDs, tournament IDs, and update metadata are omitted.

**Response:** `Array<PublicSecondPlaceRankingDto>`

```json
[
  {
    "pair_id": "uuid",
    "group_id": "uuid",
    "group_name": "string",
    "rank": 0,
    "advancement": "direct_knockout | playoff | eliminated",
    "player1": {
      "id": "uuid",
      "name": "string",
      "community": "string"
    },
    "player2": {
      "id": "uuid",
      "name": "string",
      "community": "string"
    }
  }
]
```

---

### `GET /tournaments/{tournament_id}/second-place-rankings` - Get full second place rankings (authenticated, assigned admin and superadmin)

**Response:** `Array<SecondPlaceRankingDto>`

```json
[
  {
    "id": "uuid",
    "tournament_id": "uuid",
    "pair_id": "uuid",
    "group_id": "uuid",
    "group_name": "string",
    "rank": 0,
    "advancement": "direct_knockout | playoff | eliminated",
    "player1": {
      "id": "uuid",
      "name": "string",
      "community": "string"
    },
    "player2": {
      "id": "uuid",
      "name": "string",
      "community": "string"
    },
    "updated_at": "datetime"
  }
]
```

---

### `POST /tournaments/{tournament_id}/second-place-rankings/generate` - Generate second place rankings (authenticated, assigned admin and superadmin)

Generation requires the admin or superadmin role and tournament assignment for non-superadmins. It is not public. Replacing the tournament's generated rankings is atomic: if generation cannot complete, the prior rankings are preserved.

Runner-ups are ordered by wins, point differential, points for, then `pair_id` as the final deterministic tie-breaker. Ranks up to `second_place_slots` are `direct_knockout`; if at least one active playoff phase exists, all lower-ranked runner-ups are `playoff`-eligible, otherwise they are `eliminated`. `playoff` does not itself assign a concrete playoff match slot.

**Response:** `Array<SecondPlaceRankingDto>`

---

## Prize Ranks

Prize-rank data is administrative only; viewers have no access. Amounts are integer IDR values. Responses show live-calculated amounts for unpaid rows whose rank has a live prize configuration. Paid rows show their frozen payout, and other rows show their stored snapshot ([ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)).

### `GET /tournaments/{tournament_id}/prize-ranks` - List prize ranks (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `include_deleted` - boolean (O, default: false)

**Response:** `ListResponse<PrizeRankDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "rank": 1,
      "pair_id": "uuid",
      "player1": {
        "id": "uuid",
        "name": "string",
        "community": "string"
      },
      "player2": {
        "id": "uuid",
        "name": "string",
        "community": "string"
      },
      "gross_amount": 0,
      "shuttle_deduction": 0,
      "net_amount": 0,
      "paid_at": "datetime (nullable)",
      "paid_by": "uuid (nullable)",
      "voided_at": "datetime (nullable)",
      "voided_by": "uuid (nullable)",
      "created_at": "datetime",
      "deleted_at": "datetime"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `GET /tournaments/{tournament_id}/prize-ranks/{id}` - Get prize rank by ID (authenticated, admin and superadmin)

**Response:** `PrizeRankDto`

---

### `POST /tournaments/{tournament_id}/prize-ranks` - Create prize rank (authenticated, admin and superadmin)

The admin chooses placement only. Money is system-calculated ([ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md), [ADR-0012](adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md)): `gross_amount` is the rank's configured amount, `shuttle_deduction` is the pair's unsettled shuttle usage (per player `max(usage_cost - shuttle_paid, 0)`, summed with no netting between partners) capped at gross ([ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)), and `net_amount = gross_amount - shuttle_deduction`. Any other field, including `gross_amount`, `shuttle_deduction`, or `net_amount`, is rejected with `400`.

**Request Payload:**

```json
{
  "rank": "number (R)",
  "pair_id": "uuid (R)"
}
```

**Errors:** `400` when the rank has no live prize configuration; `409` when the rank already holds `max_pairs` live prize ranks or the pair already holds a live prize rank.

**Response:** `PrizeRankDto`

---

### `PUT /tournaments/{tournament_id}/prize-ranks/{id}` - Update prize rank (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "rank": "number (O)",
  "pair_id": "uuid (O)"
}
```

Omitted fields keep their stored value. Every update recalculates and stores the amounts for the effective rank and pair, with the same `400`/`409` rules as create for the effective rank. Money fields are rejected with `400`. A paid row returns `409` until its payout is voided.

**Response:** `PrizeRankDto`

---

### `DELETE /tournaments/{tournament_id}/prize-ranks/{id}` - Soft delete prize rank (authenticated, admin and superadmin)

A paid row returns `409` until its payout is voided.

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/restore` - Restore deleted prize rank (authenticated, admin and superadmin)

Restores the prize rank's soft-deleted visibility state without changing its rank or pair, and refreshes the stored amounts. Live pair uniqueness and the rank's `max_pairs` bound still apply. Restoring into an unconfigured rank returns `400`. Restoring a live prize rank, a paid row, or into a full rank returns `409 Conflict`.

**Response:** `PrizeRankDto`

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid` - Mark prize rank as paid (authenticated, admin and superadmin)

In one transaction under the prize rank's row lock: recompute the amounts, freeze them, record `paid_at`/`paid_by`, and write the payout ledger rows linked through `prize_rank_id`. Those are `prize_payout` rows totalling `-gross_amount` (player 2 gets the floor half, player 1 the remainder) and one positive `shuttle_deposit` row per player for that player's own deduction share. Zero amounts produce no row. The row is then locked against `PUT`, `DELETE`, and restore ([ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)).

**Request Payload:**

```json
{
  "payment_method": "string (R) - cash | transfer"
}
```

Unknown fields are rejected with `400`.

**Errors:** `400` for an invalid `payment_method` or when the rank has no live prize configuration; `404` for a missing, soft-deleted, or cross-tournament prize rank; `409` when the row is already paid. Concurrent requests write the payout exactly once.

**Response:** `PrizeRankDto` with the frozen amounts

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/void-payout` - Void prize payout (authenticated, admin and superadmin)

In one transaction under the row lock: soft-delete every live ledger row linked to the prize rank, clear `paid_at`/`paid_by`, and record `voided_at`/`voided_by`. The row is unlocked and its amounts go live again. Billing and the running balance drop the voided rows. Marking the rank as paid again writes fresh rows. No request body.

**Errors:** `404` for a missing, soft-deleted, or cross-tournament prize rank; `409` when the row is not paid.

**Response:** `PrizeRankDto`

---

## Prize Configuration

Per-tournament, per-rank prize amounts ([ADR-0012](adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md)). Administrative only; viewers have no access. A prize rank can be placed only at a rank with a live configuration.

**`TournamentPrizeDto`:** `id`, `tournament_id`, `rank`, `amount` (gross per pair, IDR), `max_pairs`, `created_at`, `updated_at`, `deleted_at`.

### `GET /tournaments/{tournament_id}/prize-configs` - List prize configuration (authenticated, admin and superadmin)

**Query Parameters:** `include_deleted` - boolean (O, default: false)

**Response:** `TournamentPrizeDto[]` ordered by `rank` (not paginated).

---

### `GET /tournaments/{tournament_id}/prize-configs/{id}` - Get prize configuration (authenticated, admin and superadmin)

**Response:** `TournamentPrizeDto`

---

### `POST /tournaments/{tournament_id}/prize-configs` - Create prize configuration (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "rank": "number (R, >= 1)",
  "amount": "number (R, >= 0)",
  "max_pairs": "number (O, >= 1, default 1)"
}
```

`max_pairs: 2` at `rank: 3` models a joint third place; each pair receives the full `amount`. A second live configuration for the same rank returns `409`.

**Response:** `TournamentPrizeDto`

---

### `PUT /tournaments/{tournament_id}/prize-configs/{id}` - Update prize configuration (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "amount": "number (O, >= 0)",
  "max_pairs": "number (O, >= 1)"
}
```

`rank` is not updatable and is rejected with `400`. Delete and recreate the configuration to move it. Lowering `max_pairs` below the number of live prize ranks at that rank returns `409`. An amount change applies to unpaid prize ranks on their next read.

**Response:** `TournamentPrizeDto`

---

### `DELETE /tournaments/{tournament_id}/prize-configs/{id}` - Soft delete prize configuration (authenticated, admin and superadmin)

Returns `409` while live prize ranks hold the rank.

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/prize-configs/{id}/restore` - Restore prize configuration (authenticated, admin and superadmin)

Returns `409` if the row is live or another live configuration already holds the rank.

**Response:** `TournamentPrizeDto`

---

## Transactions

### `GET /tournaments/{tournament_id}/transactions` - List transactions (authenticated, admin and superadmin)

**Query Parameters:**

- `page` - number (O, default: 1)
- `page_size` - number (O, default: 10)
- `search` - string (O) - Case-insensitive match on player name or transaction notes
- `include_deleted` - boolean (O, default: false)
- `player_id` - uuid (O) - Filter by player
- `community_id` - uuid (O) - Filter by community
- `transaction_type` - number (O) - Filter by transaction type ID

**Response:** `ListResponse<TransactionDto>`

```json
{
  "items": [
    {
      "id": "uuid",
      "tournament_id": "uuid",
      "player_id": "uuid",
      "player_name": "string",
      "community_name": "string",
      "transaction_type": 0,
      "transaction_type_name": "string",
      "payment_method": "string",
      "amount": 0,
      "running_balance": 0,
      "notes": "string",
      "transacted_at": "date",
      "created_by": "uuid",
      "created_at": "datetime",
      "updated_at": "datetime",
      "deleted_at": "datetime",
      "prize_rank_id": "uuid (nullable) - set on rows written by a prize payout"
    }
  ],
  "total": 0,
  "page": 1,
  "limit": 10
}
```

---

### `GET /tournaments/{tournament_id}/transactions/{id}` - Get transaction by ID (authenticated, admin and superadmin)

**Response:** `TransactionDto`

---

### `POST /tournaments/{tournament_id}/transactions` - Create transaction (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "player_id": "uuid (R)",
  "transaction_type": "number (R)",
  "payment_method": "string (R)",
  "amount": "number (R)",
  "notes": "string (O)",
  "transacted_at": "date (R)"
}
```

**Response:** `TransactionDto`

---

### `PUT /tournaments/{tournament_id}/transactions/{id}` - Update transaction (authenticated, admin and superadmin)

**Request Payload:**

```json
{
  "player_id": "uuid (O)",
  "transaction_type": "number (O)",
  "payment_method": "string (O)",
  "amount": "number (O)",
  "notes": "string (O)",
  "transacted_at": "date (O)"
}
```

A row written by a prize payout (`prize_rank_id` set) returns `409`; use the prize rank's void instead.

**Response:** `TransactionDto`

---

### `DELETE /tournaments/{tournament_id}/transactions/{id}` - Soft delete transaction (authenticated, admin and superadmin)

A row written by a prize payout returns `409`.

**Response:** Success message

---

### `POST /tournaments/{tournament_id}/transactions/{id}/restore` - Restore deleted transaction (authenticated, admin and superadmin)

Restores the transaction's soft-deleted visibility state without changing its type, amount, payment method, player, or transaction date. Restoring a live transaction returns `409 Conflict`. A voided prize-payout row (`prize_rank_id` set) is never restored individually and also returns `409`.

**Response:** `TransactionDto`

---

## Billing

### `GET /tournaments/{tournament_id}/billing/players/{player_id}/outstanding` - Get player outstanding payments (authenticated, admin and superadmin)

Retrieves all outstanding charges for a specific player in a tournament, including registration fees, shuttle deposits, and other unpaid items.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `player_id` (R): Player UUID

**Response:** `PlayerOutstandingResponse`

---

### `GET /tournaments/{tournament_id}/billing/players/{player_id}/receipts` - Get player payment receipts (authenticated, admin and superadmin)

Retrieves all payment receipts for a specific player in a tournament, showing transaction details, payment methods, and timestamps.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `player_id` (R): Player UUID

**Response:** `PlayerReceiptsResponse`

---

### `GET /tournaments/{tournament_id}/billing/players/{player_id}/summary` - Get player billing summary (authenticated, admin and superadmin)

Provides a comprehensive billing summary for a specific player, including registration fees, shuttle cock usage, overall balance, and payment status.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `player_id` (R): Player UUID

**Response:** `PlayerBillingSummaryResponse`

---

### `GET /tournaments/{tournament_id}/billing/communities/{community_id}/outstanding` - Get community outstanding payments (authenticated, admin and superadmin)

Retrieves outstanding payment information for all players in a community, with pagination support. Each player's outstanding items and totals are included.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `community_id` (R): Community UUID

**Query Parameters:**

- `page` (O, default: 1): Page number for pagination
- `page_size` (O, default: 20, max: 100): Number of items per page

**Response:** `CommunityOutstandingResponse`

---

### `GET /tournaments/{tournament_id}/billing/communities/{community_id}/receipts` - Get community payment receipts (authenticated, admin and superadmin)

Retrieves payment receipt information for all players in a community, with pagination support. Shows all payment transactions made by community members.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `community_id` (R): Community UUID

**Query Parameters:**

- `page` (O, default: 1): Page number for pagination
- `page_size` (O, default: 20, max: 100): Number of items per page

**Response:** `CommunityReceiptsResponse`

---

### `GET /tournaments/{tournament_id}/billing/communities/{community_id}/summary` - Get community billing summary (authenticated, admin and superadmin)

Provides a comprehensive billing summary for an entire community, including total registration fees, shuttle deposits, and overall financial status across all players.

**Path Parameters:**

- `tournament_id` (R): Tournament UUID
- `community_id` (R): Community UUID

**Response:** `CommunityBillingSummaryResponse`

---

## Health Check

### `GET /` - API root message (public)

**Response:** HTTP 200

```json
{
  "message": "Badminton Tournament API"
}
```

---

### `GET /health` - Legacy process liveness (public)

Returns HTTP 200 whenever the process can answer. This endpoint does not check external dependencies and is not subject to endpoint-specific distributed rate limiting.

**Response:** HTTP 200

```json
{
  "status": "ok"
}
```

---

### `GET /health/live` - Process liveness (public)

Uses the same liveness semantics and response as `GET /health`.

**Response:** HTTP 200

```json
{
  "status": "ok"
}
```

---

### `GET /health/ready` - PostgreSQL readiness (public)

Performs a lightweight PostgreSQL connectivity check. Dependency details and raw errors are intentionally omitted.

**Response when reachable:** HTTP 200

```json
{
  "status": "ok"
}
```

**Response when unavailable:** HTTP 503

```json
{
  "status": "unavailable"
}
```
