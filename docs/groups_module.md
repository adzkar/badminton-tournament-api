# Groups Module — API Draft

**Base path:** `/tournaments/:tournament_id/groups`  
**Tables:** `groups` (soft delete) · `group_members` (hard delete)  
**Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

---

## Permission Matrix

| Endpoint                                         | Method | superadmin | admin (assigned) | viewer |
| ------------------------------------------------ | ------ | ---------- | ---------------- | ------ |
| `/tournaments/:tournament_id/groups`             | GET    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/groups/:id`         | GET    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/groups`             | POST   | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/groups/:id`         | PUT    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/groups/:id`         | DELETE | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/groups/:id/restore` | POST   | ✓          | ✓                | ✗      |

---

## Response Shape Reference

Every member object returned by any endpoint follows this structure:

```json
{
  "id": "uuid",
  "pair_id": "uuid",
  "player1": {
    "id": "uuid",
    "name": "Andi Firmansyah",
    "community": "Kiniminton"
  },
  "player2": {
    "id": "uuid",
    "name": "Budi Santoso",
    "community": "SKB"
  }
}
```

Resolved via: `group_members` → `player_pairs` → `players` (×2) → `communities` (×2).  
All lookups are by indexed PK/FK — one query per endpoint, no N+1.

---

## Endpoints

---

### `GET /tournaments/:tournament_id/groups`

List all active groups with their members for a tournament.

**Query params**

| Param   | Type    | Default | Notes     |
| ------- | ------- | ------- | --------- |
| `page`  | integer | `1`     | 1-based   |
| `limit` | integer | `10`    | max `100` |

**Response `200`**

```json
{
  "message": "Groups fetched successfully",
  "data": {
    "items": [
      {
        "id": "uuid",
        "tournament_id": "uuid",
        "name": "A",
        "members": [
          {
            "id": "uuid",
            "pair_id": "uuid",
            "player1": {
              "id": "uuid",
              "name": "Andi Firmansyah",
              "community": "Kiniminton"
            },
            "player2": {
              "id": "uuid",
              "name": "Budi Santoso",
              "community": "SKB"
            }
          },
          {
            "id": "uuid",
            "pair_id": "uuid",
            "player1": {
              "id": "uuid",
              "name": "Candra Wijaya",
              "community": "RMC"
            },
            "player2": {
              "id": "uuid",
              "name": "Doni Herlambang",
              "community": "RMC"
            }
          }
        ],
        "created_at": "2026-04-26T10:00:00Z",
        "deleted_at": null
      }
    ],
    "total": 8,
    "page": 1,
    "limit": 10
  }
}
```

---

### `GET /tournaments/:tournament_id/groups/:id`

Fetch a single group with its members.

**Response `200`**

```json
{
  "message": "Group fetched successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "name": "A",
    "members": [
      {
        "id": "uuid",
        "pair_id": "uuid",
        "player1": {
          "id": "uuid",
          "name": "Andi Firmansyah",
          "community": "Kiniminton"
        },
        "player2": {
          "id": "uuid",
          "name": "Budi Santoso",
          "community": "SKB"
        }
      },
      {
        "id": "uuid",
        "pair_id": "uuid",
        "player1": {
          "id": "uuid",
          "name": "Candra Wijaya",
          "community": "RMC"
        },
        "player2": {
          "id": "uuid",
          "name": "Doni Herlambang",
          "community": "RMC"
        }
      }
    ],
    "created_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Group not found",
  "error": "not_found"
}
```

---

### `POST /tournaments/:tournament_id/groups`

Create a group and assign members atomically in one transaction.  
If member insertion fails for any reason, the group row is also rolled back — no orphan groups.

**Request payload**

```json
{
  "name": "A",
  "pair_ids": [
    "uuid-pair-1",
    "uuid-pair-2",
    "uuid-pair-3",
    "uuid-pair-4"
  ]
}
```

| Field      | Type       | Required | Rules                                                                |
| ---------- | ---------- | -------- | -------------------------------------------------------------------- |
| `name`     | string     | ✓        | 1–10 chars (schema `VARCHAR(10)`)                                    |
| `pair_ids` | uuid array | ✓        | non-empty · no duplicates · all pairs must belong to this tournament |

**Response `201`**

```json
{
  "message": "Group created successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "name": "A",
    "members": [
      {
        "id": "uuid",
        "pair_id": "uuid-pair-1",
        "player1": {
          "id": "uuid",
          "name": "Andi Firmansyah",
          "community": "Kiniminton"
        },
        "player2": {
          "id": "uuid",
          "name": "Budi Santoso",
          "community": "SKB"
        }
      },
      {
        "id": "uuid",
        "pair_id": "uuid-pair-2",
        "player1": {
          "id": "uuid",
          "name": "Candra Wijaya",
          "community": "RMC"
        },
        "player2": {
          "id": "uuid",
          "name": "Doni Herlambang",
          "community": "RMC"
        }
      }
    ],
    "created_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `400` — validation failures**

```json
{
  "message": "Validation failed",
  "error": "Group name must be 1–10 characters"
}
```

```json
{
  "message": "Validation failed",
  "error": "pair_ids must not be empty"
}
```

```json
{
  "message": "Validation failed",
  "error": "Duplicate pair_ids in request"
}
```

```json
{
  "message": "Validation failed",
  "error": "One or more pair_ids do not belong to this tournament"
}
```

---

### `PUT /tournaments/:tournament_id/groups/:id`

Update group name and/or replace the full member list.  
Both fields are optional — omitting `pair_ids` leaves members unchanged.  
When `pair_ids` is provided, the entire member list is **replaced atomically** (hard-delete all existing `group_members`, then insert the new list in the same transaction).

**Request payload**

```json
{
  "name": "B",
  "pair_ids": [
    "uuid-pair-1",
    "uuid-pair-2",
    "uuid-pair-5"
  ]
}
```

| Field      | Type       | Required | Rules                                                                        |
| ---------- | ---------- | -------- | ---------------------------------------------------------------------------- |
| `name`     | string     | ✗        | 1–10 chars if provided                                                       |
| `pair_ids` | uuid array | ✗        | if provided: non-empty · no duplicates · all pairs belong to this tournament |

**Response `200`**

```json
{
  "message": "Group updated successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "name": "B",
    "members": [
      {
        "id": "uuid",
        "pair_id": "uuid-pair-1",
        "player1": {
          "id": "uuid",
          "name": "Andi Firmansyah",
          "community": "Kiniminton"
        },
        "player2": {
          "id": "uuid",
          "name": "Budi Santoso",
          "community": "SKB"
        }
      },
      {
        "id": "uuid",
        "pair_id": "uuid-pair-5",
        "player1": {
          "id": "uuid",
          "name": "Eko Prasetyo",
          "community": "Kiniminton"
        },
        "player2": {
          "id": "uuid",
          "name": "Fajar Nugroho",
          "community": "RMC"
        }
      }
    ],
    "created_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Group not found",
  "error": "not_found"
}
```

---

### `DELETE /tournaments/:tournament_id/groups/:id`

Soft-delete the group. `group_members` rows are **not** removed — they remain and are restored automatically if the group is restored.

**Response `200`**

```json
{
  "message": "Group deleted successfully",
  "data": null
}
```

**Response `404`**

```json
{
  "message": "Group not found or already deleted",
  "error": "not_found"
}
```

---

### `POST /tournaments/:tournament_id/groups/:id/restore`

Restore a soft-deleted group. Members come back intact since they were never removed on delete.

**Response `200`**

```json
{
  "message": "Group restored successfully",
  "data": null
}
```

**Response `404`**

```json
{
  "message": "Group not found or not deleted",
  "error": "not_found"
}
```

---

## Common Error Responses

**`401` — missing or invalid token**

```json
{
  "message": "Unauthorized",
  "error": "invalid_token"
}
```

**`403` — valid token, insufficient access**

```json
{
  "message": "Forbidden",
  "error": "No access to this tournament"
}
```

---

## Design Notes

**Composite payload on POST/PUT**  
Group name and `pair_ids` travel together so the service can wrap both inserts in one transaction. A dropped connection can't leave a group with zero members since Postgres rolls back the whole unit.

**Replace-all semantics on PUT `pair_ids`**  
Providing `pair_ids` sends the authoritative list, not a diff. The service hard-deletes all existing `group_members` for the group and inserts the new list in the same transaction. This matches the schema's hard-delete policy for `group_members` and avoids merge complexity.

**Soft delete preserves members**  
`groups` is soft-deleted; `group_members` is hard-delete-only per schema policy. On soft delete the member rows are intentionally left in place, so a restore brings the group back with its original membership intact.

**Join chain for member enrichment**  
`group_members` → `player_pairs` → `players` (×2) → `communities` (×2) = 5 joins per member row. All traversals are on indexed PK/FK columns. Executed as a single query — not per-member — so there is no N+1 risk. Acceptable for tournament-scale data.

**Pair ownership validation**  
Before inserting, the service must confirm all `pair_ids` belong to the same `tournament_id` as the group. This prevents cross-tournament pollution.
