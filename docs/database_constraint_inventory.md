# Database Constraint Inventory

This document records the issue #2 constraint-inventory outcome using the physical table names in the migration chain. `"match"` remains a reserved identifier and must be quoted in raw SQL.

## Decision outcomes

- **DG-06:** uniqueness on soft-deletable tables applies to live rows only through partial unique indexes with `WHERE deleted_at IS NULL`. Deleted-row values may be reused. This applies to player pairs, prize ranks, phases, rounds, and user email addresses.
- **DG-14:** player pairs use canonical storage ordering `player1_id < player2_id`. The write path normalizes reversed input before insertion or update, and the database rejects non-canonical rows. Reversed existing rows are swapped during migration because pair-member order has no competitive meaning; the original byte ordering is not recoverable.
- **DG-15:** exact match status and score-ordering checks remain pending because they depend on the issue #3 state machine and DG-04. Non-negative numeric invariants are already enforced.
- **Second-place rank shape:** `UNIQUE(tournament_id, pair_id)` is implemented because a pair cannot hold two second-place rows in one tournament. Additional uniqueness for `(tournament_id, group_id)` and rank ordering remains pending on issue #3 advancement semantics.

## Inventory status

| # | Physical table | Constraint | Status |
| --- | --- | --- | --- |
| 1 | `transaction` | `transaction_type` correct type + FK | Implemented: `smallint`, `fk_transaction_transaction_type` |
| 2 | `transaction` | `payment_method` enum | Implemented: `ck_transaction_payment_method` |
| 3 | `group_members` | `UNIQUE(group_id, pair_id)` | Implemented: `uq_group_members_group_pair` |
| 4 | `group_standing` | `UNIQUE(group_id, pair_id)` | Implemented: `uq_group_standing_group_pair` |
| 5 | `second_place_ranking` | pair/group/rank uniqueness | Partially implemented: `uq_second_place_ranking_tournament_pair`; group/rank shape gate-pending on #3 |
| 6 | `player_pairs` | `player1_id <> player2_id` | Implemented: `ck_player_pairs_distinct_players` |
| 7 | `player_pairs` | canonical duplicate prevention | Implemented: canonical-order check plus `uq_player_pairs_live_canonical` |
| 8 | `prize_rank` | `UNIQUE(tournament_id, rank)` | Implemented for live rows: `uq_prize_rank_live_tournament_rank` |
| 9 | `prize_rank` | `UNIQUE(tournament_id, pair_id)` | Implemented for live rows: `uq_prize_rank_live_tournament_pair` |
| 10 | `prize_rank` | net arithmetic | Implemented: `ck_prize_rank_net_amount` |
| 11 | `prize_rank` | non-negative amounts | Implemented: `ck_prize_rank_amounts_nonnegative` |
| 12 | `"match"` | status enum | Gate-pending on DG-15 and the #3 state machine |
| 13 | `"match"` | score/shuttle/points numeric bounds | Implemented for non-negativity and positive target: `ck_match_numeric_values`; score ordering remains gate-pending |
| 14 | `phase` | `UNIQUE(tournament_id, sequence)` | Implemented for live rows: `uq_phase_live_tournament_sequence` |
| 15 | `round` | `UNIQUE(phase_id, sequence)` | Implemented for live rows: `uq_round_live_phase_sequence` |
| 16 | `tournaments` | non-negative financial values | Implemented: `ck_tournaments_financial_nonnegative` |
| 17 | `transaction` | non-zero signed amount | Implemented: `ck_transaction_amount_nonzero`; type/sign semantics in `ck_transaction_type_sign` |
| 18 | `"match"` | distinct winner/loser | Implemented: `ck_match_distinct_winner_loser` |
| 19 | `"match"` | valid next-match slot | Implemented: `ck_match_next_slot_valid` |
| 20 | `phase` | valid phase type | Implemented: `ck_phase_type_valid` |
| 21 | `group_standing` | valid tiebreak method | Implemented: `ck_group_standing_tiebreak_valid` |
| 22 | `second_place_ranking` | valid advancement | Implemented: `ck_second_place_ranking_advancement_valid` |
| 23 | `player_registration` | valid registrant source | Implemented: `ck_player_registration_registered_by_valid` |
| 24 | `"match"` | next-match ID and slot both present or both absent | Implemented: `ck_match_next_slot_pair` |
| 25 | `"match"` | distinct pair slots | Implemented: `ck_match_distinct_pair_slots` |
| 26 | `tournaments` | valid status and date ordering | Implemented: `ck_tournaments_status_valid`, `ck_tournaments_date_order` |
| 27 | `users` | live-row email uniqueness | Implemented: permanent `users_email_key` replaced by `uq_users_live_email` |

## Migration safety notes

- Each migration begins with a preflight `DO` block that raises an explicit error when existing rows violate the target invariant. No violating production rows may be guessed or silently deleted.
- The only automatic data correction is player-pair ordering normalization. It is semantics-preserving for the domain but cannot restore the original byte ordering in a down migration.
- Check constraints are added `NOT VALID` and then validated. Because the current SeaORM migration runner wraps PostgreSQL migrations in a transaction, this does not reduce the total transaction length; it still keeps validation explicit and compatible with future non-transactional operational execution.
- Partial unique indexes use ordinary `CREATE INDEX`, not `CREATE INDEX CONCURRENTLY`, because concurrent index creation cannot run inside the migration transaction.
- Rollback migrations drop the new objects. The users-email down migration can fail if live-only semantics have allowed multiple rows with the same email after deployment; that operational case requires explicit cleanup before rollback.
- Deployed environments require a backup/snapshot and the production-like preflight output before these migrations are run.
- Local verification: all seven constraint migrations were applied to the local PostgreSQL `tournament_test_db` baseline, rolled back as a group, and reapplied successfully. The local baseline has no production-like rows, so this validates migration shape and reversibility only.
