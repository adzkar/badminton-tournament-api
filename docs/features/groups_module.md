# Groups Module — API Draft

- **Base path:** `/tournaments/{tournament_id}/groups`
- **Tables:** `groups` (soft delete) · `group_members` (hard delete)
- **Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

---

## Permission Matrix

| Endpoint                                         | Method | superadmin | admin (assigned) | viewer |
| ------------------------------------------------ | ------ | ---------- | ---------------- | ------ |
| `/tournaments/{tournament_id}/groups`             | GET    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`         | GET    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/groups`             | POST   | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`         | PUT    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`         | DELETE | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/groups/{id}/restore` | POST   | ✓          | ✓                | ✗      |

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
All lookups are by indexed PK/FK. The administrative list uses a batched member query (two queries total); the current `/public` groups list issues one member query per group.

---

## Endpoints

---

### `GET /tournaments/{tournament_id}/groups`

List all active groups with their members for a tournament.

**Query params**

| Param             | Type    | Default | Notes                        |
| ----------------- | ------- | ------- | ---------------------------- |
| `page`            | integer | `1`     | 1-based                      |
| `page_size`       | integer | `10`    | Query rows are capped at 100 |
| `search`          | string  | —       | Search by group name         |
| `include_deleted` | boolean | `false` | Include soft-deleted rows    |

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
        "updated_at": "2026-04-26T10:00:00Z",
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

### `GET /tournaments/{tournament_id}/groups/{id}`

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
    "updated_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Group not found: <uuid>",
  "error": {}
}
```

---

### `POST /tournaments/{tournament_id}/groups`

Create a group and assign members atomically in one transaction.
If member insertion fails for any reason, the group row is also rolled back — no orphan groups.

**Request payload**

```json
{
  "name": "A",
  "pair_ids": ["uuid-pair-1", "uuid-pair-2", "uuid-pair-3", "uuid-pair-4"]
}
```

| Field      | Type       | Required | Rules                                                                |
| ---------- | ---------- | -------- | -------------------------------------------------------------------- |
| `name`     | string     | ✓        | Non-empty; current service rejects values over 10 bytes (schema `VARCHAR(10)`) |
| `pair_ids` | uuid array | ✓        | non-empty · no duplicates · all pairs must belong to this tournament |

**Response `200`**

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
    "updated_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `400` — validation failures**

Validation failures use the standard error body `{"message": "<specific validation message>", "error": {}}`. Possible messages include:

- `Group empty required field: name`
- `Group name must be 10 characters or less` (the current check measures bytes)
- `Group empty required field: pair_ids`
- `Duplicate pair_ids in request`
- `One or more pairs do not belong to this tournament`

---

### `PUT /tournaments/{tournament_id}/groups/{id}`

Update group name and/or replace the full member list.
Both fields are optional — omitting `pair_ids` leaves members unchanged.
When `pair_ids` is provided, the entire member list is **replaced atomically** (hard-delete all existing `group_members`, then insert the new list in the same transaction).

**Request payload**

```json
{
  "name": "B",
  "pair_ids": ["uuid-pair-1", "uuid-pair-2", "uuid-pair-5"]
}
```

| Field      | Type       | Required | Rules                                                                        |
| ---------- | ---------- | -------- | ---------------------------------------------------------------------------- |
| `name`     | string     | ✗        | Non-empty and at most 10 bytes under current service validation              |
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
    "updated_at": "2026-04-26T10:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Group not found: <uuid>",
  "error": {}
}
```

---

### `DELETE /tournaments/{tournament_id}/groups/{id}`

Soft-delete the group. `group_members` rows are **not** removed — they remain and are restored automatically if the group is restored.

**Response `200`**

```json
{
  "message": "Group deleted successfully",
  "data": {}
}
```

A missing or cross-tournament group returns `404 Not Found`; deleting an already-deleted group returns `409 Conflict`.

---

### `POST /tournaments/{tournament_id}/groups/{id}/restore`

Restore a soft-deleted group. Members come back intact since they were never removed on delete.

**Response `200`:** the restored `GroupDto` in the standard success envelope, including its members.

A missing or cross-tournament group returns `404 Not Found`; restoring a group that is not deleted returns `409 Conflict`.

---

## Common Error Responses

**`401` — missing or invalid token**

```json
{
  "message": "Unauthorized",
  "error": {}
}
```

**`403` — valid token, insufficient access**

```json
{
  "message": "Forbidden",
  "error": {}
}
```

---

## Design Notes

**Composite payload on POST/PUT**

Group name and `pair_ids` travel together so the service can wrap both inserts in one transaction. A dropped connection can't leave a group with zero members since Postgres rolls back the whole unit.

**Replace-all semantics on PUT `pair_ids`**

Providing `pair_ids` sends the authoritative list, not a diff. The service hard-deletes all existing `group_members` for the group and inserts the new list in the same transaction. This matches the schema's hard-delete policy for `group_members` and avoids merge complexity.

**Soft delete preserves members**

Cross-resource soft-delete rules are in [Soft-Delete Visibility Rules](../soft_delete_visibility.md).

`groups` is soft-deleted; `group_members` is hard-delete-only per schema policy. On soft delete the member rows are intentionally left in place, so a restore brings the group back with its original membership intact.

**Join chain for member enrichment**

`group_members` → `player_pairs` → `players` (×2) → `communities` (×2) = 5 joins per member row. All traversals are on indexed PK/FK columns. Administrative list enrichment is batched rather than per-member; the current `/public` groups list performs one member query per group, which is acceptable at current tournament scale but is not a no-N+1 guarantee.

**Pair ownership validation**

Before inserting, the service must confirm all `pair_ids` belong to the same `tournament_id` as the group. This prevents cross-tournament pollution.
