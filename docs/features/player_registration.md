## New Table: `player_registrations`

This is the only new table needed. The `players` table already exists — registration is just a status layer on top of it.

| Column          | Type        | Constraints                                       | Notes                                        |
| --------------- | ----------- | ------------------------------------------------- | -------------------------------------------- |
| `id`            | UUID        | PK                                                | App-generated                                |
| `tournament_id` | UUID        | NOT NULL, FK → `tournaments.id` ON DELETE CASCADE |                                              |
| `player_id`     | UUID        | NOT NULL, FK → `players.id`                       |                                              |
| `registered_at` | TIMESTAMPTZ | NOT NULL, DEFAULT now()                           |                                              |
| `registered_by` | VARCHAR(50) | NOT NULL                                          | `"self"`, `"admin"`, or `"superadmin"`       |
| `device_info`   | TEXT        | NULL                                              | Optional: browser/UA string from their phone |

**Unique constraint:** (`tournament_id`, `player_id`) — a player registers once per tournament

**No `deleted_at`** — registration is either present or not. To undo, hard delete the row. No soft delete needed here since it's a simple event record.

**No `updated_at`** — registration is immutable once created. It happened at `registered_at`, period.

---

## Relation to Existing Tables

```
tournaments
  └── players                    (already exists, scoped to tournament)
        └── player_registrations (new — one row per registered player per tournament)

player_registrations.tournament_id → tournaments.id
player_registrations.player_id     → players.id
```

The `players` table already has `tournament_id`, so a player is already scoped to a tournament. The registration table doesn't need to re-derive that relationship — but keeping `tournament_id` on `player_registrations` directly allows efficient queries like "give me all registered players for tournament X" without joining through `players`.

## Endpoints

### 1. `GET /tournaments/{tournament_id}/player-registrations`

Returns all players in the tournament with their registration status.

**RBAC:** `superadmin`, `admin` (contextual — assigned tournament only)

**Query parameters:** `page` (default 1), `page_size` (default 10, capped at 100), optional `search`, and optional `include_deleted` (default false).

**Response shape:**

```json
{
  "message": "Players retrieved successfully",
  "data": {
    "items": [
      {
        "id": "uuid",
        "name": "John Doe",
        "community": "Jakarta Badminton Club",
        "registration": {
          "registered": true,
          "registered_at": "2025-04-26T08:30:00Z"
        }
      }
    ],
    "total": 64,
    "page": 1,
    "limit": 10
  }
}
```

---

### 2. `GET /public/tournaments/{tournament_id}/player-registrations/{player_id}`

Returns a single player's detail + registration status. This is the page that opens when the QR code is scanned.

**RBAC:** Public through the deliberate `/public` QR surface.

**Response shape:**

```json
{
  "message": "Player retrieved successfully",
  "data": {
    "id": "uuid",
    "name": "John Doe",
    "community": "Jakarta Badminton Club",
    "tournament": {
      "id": "uuid",
      "name": "Open Tournament April 2025"
    },
    "registration": {
      "registered": false,
      "registered_at": null
    }
  }
}
```

The same minimized detail is available to staff through protected `GET /tournaments/{tournament_id}/player-registrations/{player_id}`.

---

### 3. `POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register`

The player taps "Register" on their phone. Creates a row in `player_registrations`.

**RBAC:** Public through the deliberate `/public` QR surface. Public registration always records `registered_by` as `self`, even if a token is supplied.

**Request body:** empty or optional `{ "device_info": "..." }`; `device_info` is limited to 512 bytes

**Behavior:**

- Requests are Redis-rate-limited by player+IP and aggregate IP before registration state is inspected
- If already registered → return `409 Conflict` with a clear message
- If the path tournament does not own the player → `404 Not Found` (missing and cross-tournament players are indistinguishable)
- If tournament or player doesn't exist → `404 Not Found`
- On success → `200 OK`

**Response shape:**

```json
{
  "message": "Player registered successfully",
  "data": {
    "player_id": "uuid",
    "tournament_id": "uuid",
    "registered_at": "2025-04-26T08:30:00Z"
  }
}
```

The response intentionally omits `registered_by` and `device_info`.

---

### 4. `POST /tournaments/{tournament_id}/player-registrations/{player_id}/register`

Staff registration for the backoffice. Tournament access is verified before the mutation; assigned admins receive `admin` attribution and superadmins receive `superadmin` attribution.

**RBAC:** `superadmin`, `admin` (contextual)

**Response shape:**

```json
{
  "message": "Player registered successfully",
  "data": {
    "player_id": "uuid",
    "tournament_id": "uuid",
    "registered_at": "2025-04-26T08:30:00Z",
    "registered_by": "admin",
    "device_info": "staff-device"
  }
}
```

---

### 5. `DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register`

Admin undoes a registration (e.g. player scanned by mistake, or wrong player). Tournament access is verified before deletion.

**RBAC:** `superadmin`, `admin` (contextual)

**Behavior:** Hard deletes the `player_registrations` row and returns HTTP 200 with `{"message": "Registration deleted successfully", "data": {}}`.

---

### 6. `GET /tournaments/{tournament_id}/player-registrations/summary`

Quick stats for the admin dashboard — how many have registered vs total.

**RBAC:** `superadmin`, `admin` (contextual)

**Response shape:**

```json
{
  "message": "Registration summary retrieved successfully",
  "data": {
    "total_players": 64,
    "registered": 47,
    "unregistered": 17,
    "registration_rate": 0.734
  }
}
```

---

## RBAC Summary

| Endpoint                                                                             | Method | superadmin | admin | viewer | public |
| ------------------------------------------------------------------------------------ | ------ | ---------- | ----- | ------ | ------ |
| `/tournaments/{tournament_id}/player-registrations`                                             | GET    | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}`                                       | GET    | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}/register`                              | POST   | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}/register`                              | DELETE | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/{tournament_id}/player-registrations/summary`                                     | GET    | ✓          | ✓\*   | ✗      | ✗      |
| `/public/tournaments/{tournament_id}/player-registrations/{player_id}`                                | GET    | ✓          | ✓     | ✓      | ✓      |
| `/public/tournaments/{tournament_id}/player-registrations/{player_id}/register`                       | POST   | ✓          | ✓     | ✓      | ✓      |

\* Contextual — admin must be assigned to the tournament via `tournament_admins`

The two public endpoints intentionally require no JWT. The QR code is the "credential" — knowing the URL means you have physical access to the printed QR, which is sufficient trust for this use case. They are isolated under `/public` so the administrative API can remain protected on the unprefixed paths.

---

## Key Design Decisions

**Why keep `tournament_id` on `player_registrations` when `players` already has it?** Denormalization for query performance. Filtering registrations by tournament without joining `players` first is much faster, and the value is immutable so there's no sync risk.

**Why are the QR limits not part of RBAC?** Rate limiting is abuse control rather than authorization. The public registration endpoint uses Redis-backed distributed sliding-window limits (10/minute per player+IP and 60/minute per IP by default) before registration state is inspected. Limits are shared across application instances and fail closed if Redis is unavailable.

**Why `registered_by` as a string rather than FK to `users`?** Because the player registering themselves has no user account. Using `"self"` vs `"admin"` as a string enum preserves the audit trail without forcing a nullable FK that would be null most of the time.

---

## Integration with Existing Endpoints

The tournament-scoped admin endpoints (`/tournaments/{tournament_id}/players`, `/tournaments/{tournament_id}/player-pairs`) include registration status for administrative management use cases. This is separate from the public endpoints designed for QR-based self-registration.

### Updated Endpoints

**`GET /tournaments/{tournament_id}/players`** (admin/superadmin only)

- Add `registration` field to `PlayerDto` response
- Query: LEFT JOIN `player_registrations` on `(tournament_id, player_id)`
- Performance impact: ~1-2ms per query (indexed join)

**`GET /tournaments/{tournament_id}/players/{id}`** (admin/superadmin only)

- Add `registration` field to `PlayerDto` response
- Same query pattern as above

**`GET /tournaments/{tournament_id}/player-pairs`** (admin/superadmin only)

- Add `registration` field to both `player1` and `player2` in `PlayerPairDto`
- Query: Two LEFT JOINs or subquery approach
- Performance impact: ~2-3ms per query

**`GET /tournaments/{tournament_id}/player-pairs/{id}`** (admin/superadmin only)

- Add `registration` field to both players
- Same query pattern as above

### Performance Analysis

**Why it's safe:**

- Unique constraint on `(tournament_id, player_id)` provides automatic indexing
- Typical tournament sizes are small (64-128 players), not thousands
- LEFT JOIN is a cheap operation compared to aggregations
- Denormalized `tournament_id` on `player_registrations` avoids joining through `players` table

**Implementation:**

```rust
#[derive(Serialize)]
pub struct RegistrationStatusDto {
    pub registered: bool,
    pub registered_at: Option<DateTime<Utc>>,
}
```

### Architectural Separation

| Purpose                  | Endpoints                    | RBAC                  | Use Case                                               |
| ------------------------ | ---------------------------- | --------------------- | ------------------------------------------------------ |
| Admin management         | `/tournaments/{tournament_id}/players`, `/tournaments/{tournament_id}/player-pairs`, unprefixed registration endpoints | Admin/superadmin | Player/pair and staff-registration management |
| Public self-registration | `/public/tournaments/{tournament_id}/player-registrations/*` | Public QR only | Player self-registration via QR code                   |

The two endpoint families serve different use cases and are kept separate to maintain clear RBAC boundaries and URL patterns.
