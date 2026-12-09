# Database Integrity Preflight and Migration Safety

This document is the WS-02 operating procedure for adding database constraints safely. It exists so constraint migrations are not written blind and every migration PR can cite the same live-schema verification, violation inventory, cleanup decision, rollback expectation, and locking impact.

## Scope

The migration chain is the source of truth for physical schema names. The database uses singular names for these tables:

- `transaction`
- `transaction_type`
- `prize_rank`
- `match`
- `round`
- `phase`
- `group_standing`
- `second_place_ranking`
- `player_registration`

The remaining core tables are plural. `match` and `transaction` should be quoted in handwritten SQL for clarity and safety. Do not rely on older prose documentation when it disagrees with the migration chain or live database inspection.

## Recorded WS-02 implementation decisions

These are the interim implementation decisions approved for this stack. They do not close the product/schema decision gates by themselves; final gate closeout still needs to be recorded on the issue.

### DG-06: soft-delete uniqueness

Use partial uniqueness over live rows for soft-deletable tables:

```sql
WHERE deleted_at IS NULL
```

This includes `users.email`. A soft-deleted email may therefore be reused by a new live account, while two live accounts cannot share the same email value. Permanent historical reservation of deleted emails is explicitly not the interim behavior.

Tables without `deleted_at` keep unconditional uniqueness constraints.

### DG-14: player-pair duplicates

Use canonical pair ordering:

```text
player1_id < player2_id
```

Application write paths normalize the two player IDs before insert/update. The database rejects self-pairing and noncanonical ordering, and a partial unique index prevents duplicate live canonical pairs within one tournament. Existing reversed rows must be normalized before the constraint is enforced.

### DG-07: cross-tournament integrity

Use hybrid enforcement:

| Relationship | Implemented enforcement |
| --- | --- |
| `transaction.player_id` belongs to `transaction.tournament_id` | Composite foreign key |
| `prize_rank.pair_id` belongs to `prize_rank.tournament_id` | Composite foreign key |
| `transaction.prize_rank_id` belongs to `transaction.tournament_id` | Composite foreign key `fk_transaction_prize_rank_same_tournament` onto `uq_prize_rank_tournament_id` (`m20261209_000000_add_prize_payout_tracking`, ADR-0014) |
| `player_pairs.player1_id`/`player2_id` belong to `player_pairs.tournament_id` | Composite foreign keys |
| `players.community_id` belongs to `players.tournament_id` | Composite foreign key |
| `player_registration.player_id` belongs to `player_registration.tournament_id` | Composite foreign key |
| `second_place_ranking.pair_id`/`group_id` belong to `second_place_ranking.tournament_id` | Composite foreign keys |
| `"match"` pair, winner/loser, court, and next-match references belong to `"match".tournament_id` | Composite foreign keys where directly expressible |
| `"match"` denormalized player/community references (`player_a_id`, `player_a2_id`, `player_b_id`, `player_b2_id`, `community_a_id`, `community_b_id`) belong to `"match".tournament_id` | Application validation inside the writing transaction for interim enforcement and pair-derived consistency; composite foreign keys for existence and tournament scope |
| `"match".round_id` belongs through `round -> phase` to `"match".tournament_id` | Application validation inside the writing transaction |
| `group_members.pair_id` belongs to the group's tournament | Application validation inside the writing transaction |
| `group_standing.pair_id` belongs to the group's tournament | Application validation inside the writing transaction |

The validation-only rows are derived relationships that would otherwise require denormalized `tournament_id` columns or trigger logic. `m20261203_020000_add_tournament_scoped_unique_indexes` adds the composite-FK target indexes, and `m20261203_020100_enforce_cross_tournament_integrity` adds the direct composite foreign keys. Match creation validates `round -> phase` inside its insert transaction through `tournament_integrity::ensure_round_in_tournament`; group-member and group-standing writes validate group/pair tournament alignment inside their write transactions through `ensure_group_pair_same_tournament`. The composite match foreign keys use PostgreSQL column-list `ON DELETE SET NULL (column)` behavior, so PostgreSQL 15+ is required (the supported deployment image is PostgreSQL 16). Both migrations were applied, rolled back together, and reapplied successfully against the empty local PostgreSQL baseline; as with the core constraints, this validates reversibility but not production-data cleanliness.

The denormalized match player/community columns currently have indexes but no foreign keys. Plain foreign keys are not the target end state because they would enforce existence only; the composite foreign keys in the DG-07 table are needed to enforce both existence and tournament scope. Until composite enforcement exists, the preflight inventories both dangling references and cross-tournament references for them.

### DG-15: match status and score semantics

Exact match status transitions and winner/loser score ordering remain gate-pending because WS-03 owns the match state machine and DG-04 is unresolved. WS-02 still implements the non-gated numeric invariants:

- `winner_score >= 0` when present
- `loser_score >= 0` when present
- `shuttles_used >= 0` when present
- `points_to_win > 0` when present
- `winner_id <> loser_id` when both are present
- `pair_a_id <> pair_b_id` when both are present
- `next_match_id` and `next_match_slot` are both present or both absent
- `next_match_slot` is `pair_a` or `pair_b` when present

## Required preflight workflow

Run the read-only preflight before writing or deploying each constraint migration:

```bash
psql "$DATABASE_URL" -v ON_ERROR_STOP=0 -f scripts/preflight_integrity.sql
```

For a schema-scoped test database, first arrange for the desired schema to be the `current_schema()` (for example through the connection's `search_path`). The script reports `current_database()` and `current_schema()` so reviewers can verify where it ran.

For each violation class returned by the script:

1. Decide whether the rows are valid legacy data, data requiring an explicit cleanup migration, or data requiring a manual operational correction.
2. Do not silently delete or rewrite user data.
3. Record the row counts and cleanup decision in the migration PR. Redact emails, names, notes, and other user-identifying values before pasting output.
4. Re-run the preflight after cleanup and record the clean result before enforcing the constraint.

## Migration safety checklist

Every constraint or index migration PR must state:

- the environment/schema inspected;
- the preflight query output summary;
- whether data was clean or which cleanup migration/runbook step handles violations;
- the backup or snapshot expectation for deployed environments;
- the rollback plan, including whether reversal is a working down migration or manual;
- expected lock modes and table-rewrite impact;
- whether the constraint is added directly, added `NOT VALID` and then validated, or implemented as a partial unique index.

Prefer `NOT VALID` plus `VALIDATE CONSTRAINT` for existing foreign keys and checks where PostgreSQL supports that shape. The current SeaORM migrator wraps PostgreSQL migration execution in a transaction, so `CREATE INDEX CONCURRENTLY` cannot be run through the normal migration runner. Use ordinary index migrations with an explicit lock-impact note, or document a separate operational concurrent-index step when a deployed table is large enough to justify it.

## Local baseline

The initial local baseline is intentionally limited: it verifies script syntax and the migrated local development schema only. The inspected database had already advanced through later WS-02 enforcement migrations, so its constraint and index inventory is richer than a fresh build of this branch's migration chain; treat the clean result as a script and data-quality check, not proof of what a fresh chain enforces. It is not evidence that production data is clean. Production or sanitized production-like output remains an operational prerequisite for deploying constraint migrations.

Local execution summary:

- Environment: local PostgreSQL `tournament_test_db` (PostgreSQL 17.10)
- Schema: `public`
- Physical objects: all 20 application tables plus `seaql_migrations`; the initial pre-migration inspection confirmed `transaction.transaction_type` as `integer` while `transaction_type.id` was `smallint`
- Data baseline: no tournament, player, match, ledger, prize, group, or registration rows; three disabled legacy user rows remain as expected after the credential cleanup migration
- Result: script executed successfully with no SQL errors and zero violation rows in every violation section

This baseline validates the script and migration-chain shape only. It does not satisfy the production-data preflight requirement because it contains no production-like tournament data.

## Migration safety notes

### `m20261203_000100_enforce_transaction_integrity`

- Preflight coverage: invalid transaction-type references, invalid payment methods, zero amounts, and type/sign conflicts are checked before the type conversion. The migration raises an explicit error if any such row exists.
- Schema change: `transaction.transaction_type` is converted from `integer` to `smallint`, then referenced to `transaction_type(id)`.
- Checks added: `payment_method IN ('transfer', 'cash')`, `amount <> 0`, and the documented type/sign semantics for transaction types 1–5.
- Locking impact: the `ALTER COLUMN TYPE` rewrite takes an `ACCESS EXCLUSIVE` lock on `"transaction"` for the rewrite window. Constraint validation scans the table but the normal SeaORM migration transaction means `NOT VALID` does not shorten the overall migration transaction; the shape is still used so the migration is explicit and future-operable.
- Rollback: the down migration drops the new constraints and converts the column back to `integer`. Deployed environments still require a backup/snapshot before running the migration.
- Data cleanup: no automatic deletion or semantic reclassification is performed. Any violation returned by the preflight requires explicit operational remediation before this migration can succeed.
- Local verification: the migration was applied, rolled back one step, and reapplied successfully against the local PostgreSQL `tournament_test_db` baseline. Afterward, `transaction.transaction_type` inspected as `smallint` and the preflight script completed with zero violation rows.

### `m20261204_000000_add_query_driven_indexes`

- Preflight coverage: no data-correctness preflight is required because all five objects are non-unique indexes and cannot reject existing rows. Production deployment still needs table-size and write-rate inspection because index creation has locking and write-amplification impact.
- Query rationale: `docs/database_schema.md` records the concrete repository query path for every index. Do not add additional indexes without that query-shape evidence.
- Locking impact: each ordinary `CREATE INDEX` takes a `SHARE` lock on its table, permitting reads but blocking writes for the build window. `DROP INDEX` takes a stronger table lock briefly during rollback. The SeaORM migrator runs PostgreSQL migrations in one transaction, so this migration cannot use `CREATE INDEX CONCURRENTLY`; deployed environments with large or continuously written tables must use a maintenance window or an explicitly approved operational concurrent-index plan instead of treating the migration as zero-downtime.
- Write amplification: each live ledger insert maintains three additional transaction indexes; group-member and player writes each maintain one additional index. This is accepted because the indexed ledger/reverse lookups are documented hot paths, but it is part of the deployment trade-off.
- Rollback: the down migration drops the five indexes and does not rewrite table data. No user-data cleanup is involved.
- Soft-delete behavior: the three transaction indexes are partial over live ledger rows and support the normal list/count/running-balance paths. The player-community index is deliberately not partial because financial-ledger community expansion must still resolve players whose rows were later soft-deleted. Rare `include_deleted=true` administrative ledger reads intentionally do not receive extra permanent index coverage.
- Local verification: the migration was applied, rolled back one step, and reapplied successfully against disposable PostgreSQL schemas by `query_index_migration_rolls_back_and_reapplies`. As with other local verification, this proves migration shape/reversibility but not production table size or lock duration.

## Constraint-error naming guidance

New constraints should use explicit stable names beginning with the physical table name, for example `ck_transaction_amount_nonzero` or `uq_player_pairs_live_canonical`. Error mapping must not rely on guessed plural names or dead constraint names. Application validation remains responsible for user-friendly errors; database constraints are the enforcement of last resort.
