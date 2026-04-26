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

### 1. `GET /tournaments/:tournament_id/players`

Returns all players in the tournament with their registration status.

**RBAC:** `superadmin`, `admin` (contextual — assigned tournament only)

**Response shape:**

```json
{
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
      },
      {
        "id": "uuid",
        "name": "Jane Smith",
        "community": null,
        "registration": {
          "registered": false,
          "registered_at": null
        }
      }
    ],
    "total": 64,
    "page": 1,
    "limit": 10
  }
}
```

This is a LEFT JOIN from `players` to `player_registrations`. Unregistered players show `registered: false`.

---

### 2. `GET /tournaments/:tournament_id/players/:player_id`

Returns a single player's detail + registration status. This is the page that opens when the QR code is scanned.

**RBAC:** **Public (no auth required)** — this must be accessible from the player's own phone without them having an account.

**Response shape:**

```json
{
  "data": {
    "id": "uuid",
    "name": "John Doe",
    "community": "Jakarta Badminton Club",
    "tournament": {
      "id": "uuid",
      "name": "Open Tournament April 2025"
    },
    "registration": {
      "registered": false
    }
  }
}
```

---

### 3. `POST /tournaments/:tournament_id/players/:player_id/register`

The player taps "Register" on their phone. Creates a row in `player_registrations`.

**RBAC:** **Public (no auth required)** — same reason as above, the player has no account.

**Request body:** empty or optional `{ "device_info": "..." }`

**Behavior:**

- If already registered → return `409 Conflict` with a clear message ("You've already registered")
- If player doesn't belong to this tournament → `404 Not Found`
- If tournament doesn't exist → `404 Not Found`
- On success → `201 Created`

**Response shape:**

```json
{
  "data": {
    "player_id": "uuid",
    "tournament_id": "uuid",
    "registered_at": "2025-04-26T08:30:00Z"
  }
}
```

---

### 4. `DELETE /tournaments/:tournament_id/players/:player_id/register`

Admin undoes a registration (e.g. player scanned by mistake, or wrong player).

**RBAC:** `superadmin`, `admin` (contextual)

**Behavior:** Hard deletes the `player_registrations` row. Returns `204 No Content`.

---

### 5. `GET /tournaments/:tournament_id/registrations/summary`

Quick stats for the admin dashboard — how many have registered vs total.

**RBAC:** `superadmin`, `admin` (contextual)

**Response shape:**

```json
{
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

| Endpoint                                 | Method | superadmin | admin | viewer | public |
| ---------------------------------------- | ------ | ---------- | ----- | ------ | ------ |
| `/tournaments/:id/players`               | GET    | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/:id/players/:pid`          | GET    | ✓          | ✓     | ✓      | ✓      |
| `/tournaments/:id/players/:pid/register` | POST   | ✓          | ✓     | ✓      | ✓      |
| `/tournaments/:id/players/:pid/register` | DELETE | ✓          | ✓\*   | ✗      | ✗      |
| `/tournaments/:id/registrations/summary` | GET    | ✓          | ✓\*   | ✗      | ✗      |

\* Contextual — admin must be assigned to the tournament via `tournament_admins`

The two public endpoints (GET player detail + POST register) intentionally require no JWT. The QR code is the "credential" — knowing the URL means you have physical access to the printed QR, which is sufficient trust for this use case.

---

## Key Design Decisions

**Why keep `tournament_id` on `player_registrations` when `players` already has it?** Denormalization for query performance. Filtering registrations by tournament without joining `players` first is much faster, and the value is immutable so there's no sync risk.

**Why no rate limiting mentioned in the RBAC?** You'll want to add IP-based rate limiting on the public POST endpoint specifically. Without it, someone could spam register/unregister (if you ever add a self-unregister). Not a schema concern but worth flagging for the middleware layer.

**Why `registered_by` as a string rather than FK to `users`?** Because the player registering themselves has no user account. Using `"self"` vs `"admin"` as a string enum preserves the audit trail without forcing a nullable FK that would be null most of the time.

---

## Integration with Existing Endpoints

The existing global endpoints (`/players`, `/player_pairs`) will be updated to include registration status for admin management use cases. This is separate from the tournament-scoped public endpoints designed for QR-based self-registration.

### Updated Endpoints

**`GET /players`** (admin/superadmin only)

- Add `registration` field to `PlayerDto` response
- Query: LEFT JOIN `player_registrations` on `(tournament_id, player_id)`
- Performance impact: ~1-2ms per query (indexed join)

**`GET /players/{id}`** (admin/superadmin only)

- Add `registration` field to `PlayerDto` response
- Same query pattern as above

**`GET /player_pairs`** (admin/superadmin only)

- Add `registration` field to both `player1` and `player2` in `PlayerPairDto`
- Query: Two LEFT JOINs or subquery approach
- Performance impact: ~2-3ms per query

**`GET /player_pairs/{id}`** (admin/superadmin only)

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
| Admin management         | `/players`, `/player_pairs`  | Admin/superadmin      | Global player/pair management with registration status |
| Public self-registration | `/tournaments/:id/players/*` | Mixed (public for QR) | Player self-registration via QR code                   |

The two endpoint families serve different use cases and are kept separate to maintain clear RBAC boundaries and URL patterns.
