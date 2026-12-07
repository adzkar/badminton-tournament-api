# Soft-Delete Visibility Rules

This is the canonical per-resource reference for how soft-deleted rows behave in lists, counts, detail lookups, embedded (enriched) data, restore, parent/child visibility, and uniqueness. It consolidates rules that were previously spread across [API Endpoints](api_endpoints.md#soft-delete-visibility-and-restore-behavior), [Endpoint Policy Matrix](endpoint_policy_matrix.md), [Groups Module](features/groups_module.md), and [Database Schema](database_schema.md#-delete-policy-per-module). Route authorization (who may delete or restore) is owned by the endpoint policy matrix; database uniqueness constraints are owned by the [Database Constraint Inventory](database_constraint_inventory.md).

Table names below are the physical PostgreSQL names used by migrations.

## Global rules

These apply to every soft-deletable resource unless the per-resource table says otherwise.

| Concern | Rule |
| --- | --- |
| Storage | A non-null `deleted_at TIMESTAMPTZ` marks the row as deleted. Delete sets it; only the restore endpoint clears it. Soft deletion does not copy timestamps onto child rows. |
| Administrative list | Active rows only by default. `include_deleted=true` adds deleted rows. |
| Administrative count (`total`) | Uses the same `include_deleted` filter as the returned page, so `total` always matches the visible set. |
| Administrative detail (`GET .../{id}`) | Active rows only. A soft-deleted row returns `404 Not Found`, the same response as a missing or cross-tournament row. Detail routes do not accept `include_deleted`. |
| Update | Active rows only. A soft-deleted row returns `404`. |
| Delete | Deleting an already-deleted row returns `409 Conflict`. |
| Restore | Restoring a row that is not deleted returns a distinct `409 Conflict`. Tournament access and path/resource tournament binding are checked before the mutation. If authorization or binding fails, `deleted_at` stays unchanged. |
| Restore and uniqueness | Uniqueness on soft-deletable tables applies to live rows only (DG-06, partial unique indexes `WHERE deleted_at IS NULL`). A deleted row's identity can be reused while it is deleted. If another live row now has the same unique identity, restore is rejected. Neither row is replaced or hidden. |
| Public (`/public/...`) | Never returns soft-deleted rows. `include_deleted` is ignored. Public child routes return `404` when the parent tournament is soft-deleted. |
| Public enrichment | Soft-deleted related display data is suppressed. A row that cannot be rendered without an active embedded relation is omitted, for example matches below deleted rounds or phases, pairs or rankings with deleted members or communities, and deleted group members. Nullable embedded match court, group, and pair objects serialize as `null`. Player community labels can fall back to `"Unknown"`. |

## Per-resource behavior

| Resource (table) | List / count `include_deleted` | Detail | Enrichment of deleted relations (admin) | Restore | Uniqueness interaction |
| --- | --- | --- | --- | --- | --- |
| Users (`users`) | Yes | Active only | — | `POST /users/{id}/restore`, superadmin only | Email is unique among live rows only (`uq_users_live_email`). Authentication reloads only non-deleted users, so a deleted user's token stops working on the next request. |
| Tournaments (`tournaments`) | Yes | Active only | — | `POST /tournaments/{id}/restore`, superadmin only | — |
| Communities (`communities`) | Yes | Active only | Player and single-transaction responses resolve community names with an active-only lookup and fall back to `"Unknown"` | Tournament-scoped admin/superadmin | — |
| Players (`players`) | Yes | Active only | Registration list (`GET /tournaments/{id}/player-registrations`) applies its `include_deleted` flag to the player rows it lists | Tournament-scoped admin/superadmin | Ledger community filters still expand to players that were soft-deleted later, so their transactions stay reachable (see the `idx_players_community_id` note in the schema). |
| Player pairs (`player_pairs`) | Yes | Active only | Admin lists keep pairs whose members are deleted. Public lists omit them. | Tournament-scoped admin/superadmin | Canonical pair is unique among live rows (`uq_player_pairs_live_canonical`). Restore fails if another live pair uses the same players. Delete clears the pair's stored standing `position`/`tiebreak_method`, and restore does not bring them back. Positions are recalculated from active standings. |
| Courts (`courts`) | Yes | Active only | Public match payloads serialize a deleted court as `null` | Tournament-scoped admin/superadmin | — |
| Groups (`groups`) | Yes | Active only | Admin group detail and list include members even when the member pair or player is deleted. Public responses omit those members. | Tournament-scoped admin/superadmin | Deleting a group leaves its `group_members` rows in place (hard-delete-only table), so restore brings the group back with its original membership. |
| Phases (`phase`) | Yes | Active only | Public match lists omit matches whose round or phase is deleted. Admin match lists do not filter on round or phase deletion. | Tournament-scoped admin/superadmin | `(tournament_id, sequence)` is unique among live rows (`uq_phase_live_tournament_sequence`). Only active playoff phases count for ADR-0009 runner-up eligibility. |
| Rounds (`round`) | Yes | Active only | Same as phases | `POST /phases/{phase_id}/rounds/{id}/restore`. The tournament is derived from the parent phase. | `(phase_id, sequence)` is unique among live rows (`uq_round_live_phase_sequence`) |
| Transactions (`transaction`) | Yes | Active only | The single-row DTO uses active-only player and community lookups (`"Unknown"` fallback) | Restores visibility only. Type, amount, payment method, player, and `transacted_at` are unchanged and the date is not revalidated. | Running balances are computed over live rows only. Deleted rows shown with `include_deleted=true` return `running_balance: null`. Billing aggregates ignore deleted rows. |
| Prize ranks (`prize_rank`) | Yes | Active only | Pair and player names resolve even when the pair or players are soft-deleted | Restores visibility only. Rank, pair, and amounts are unchanged. | `(tournament_id, pair_id)` is unique among live rows (`uq_prize_rank_live_tournament_pair`). `rank` is intentionally not unique. |

## Resources without soft delete

| Table | Delete behavior | Visibility consequence |
| --- | --- | --- |
| `group_members` | Hard delete. Membership is replaced atomically through `PUT /tournaments/{tournament_id}/groups/{id}`. | Survives group soft delete (see Groups above). |
| `player_registration` | Hard delete (`DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register`) | There is no deleted state to show or restore. |
| `"match"` | No delete of any kind | Participant player and community columns are materialized snapshots under [ADR-0010](adr/0010-materialize-match-participant-snapshots-at-assignment-writes.md). Soft-deleting a pair or player does not erase an existing snapshot. Billing shuttle-usage aggregation reads those snapshot columns. |
| `group_standing`, `second_place_ranking` | No delete. Update or replace only. | Public standings and ranking reads omit rows whose group or pair is soft-deleted. Administrative behavior here is defined by each endpoint section in [API Endpoints](api_endpoints.md). |
| `user_roles`, `tournament_admins` | Hard delete | — |
| `roles`, `transaction_type` | Seed only, never deleted | — |

## Parent/child visibility

- Soft-deleting a parent never cascades `deleted_at` to children. Children stay bound to their original tournament or parent. They can still appear in administrative lists, and public and active operational queries omit them.
- **Public:** a soft-deleted tournament makes every public child route return `404`. Below the tournament, the public enrichment rules above apply.
- **Administrative, incomplete:** administrative child routes do not uniformly check whether the parent tournament is soft-deleted. Tournament access is decided from `tournament_admins` assignment or the superadmin role and does not inspect the tournament's `deleted_at`. Some handlers do load the tournament through an active-only lookup and return `404`, for example the registration list. The behavior of administrative child reads and writes under a soft-deleted tournament is therefore not yet a defined contract. Do not rely on either outcome.

## Change policy

Any change to list, count, detail, enrichment, or restore visibility for a resource must update this document, [API Endpoints](api_endpoints.md), and the affected feature document in the same pull request.
