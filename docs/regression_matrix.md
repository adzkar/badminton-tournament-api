# Regression matrix: production-readiness milestone closeout

This is the final closeout matrix for #39 (WS-05.6). Each scenario in the #39 regression list maps to exactly one of the following:

- **Test:** an executable test, written as `path::test_name`. Integration tests in `tests/` need `TEST_DATABASE_URL` (see [README.md](../README.md#running-tests)). Unit tests live in `src/`.
- **Decision:** a documentation-only decision. It links the ADR, or the canonical document that records the interim invariant.
- **Gap / non-goal:** an explicit non-goal, or a recorded gap, with an owner and the reason.

Audited against `origin/master` at `db289ca` (#26 closed; #83 merged for #32 L1/L2) on 2026-12-08. When a behavior change makes a row stale, update this file in the same pull request.

## Decision inputs

| Gate | Status | Where it is recorded |
| --- | --- | --- |
| DG-01 public registration / viewer model | **deferred.** Registration disabled, only superadmins create users, viewers have no financial access | [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) |
| DG-02 public endpoint inventory | **open.** 22 public pairs and public second-place rankings confirmed; QR token design pending | [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md), #92 |
| DG-03 authorization failure semantics | decided: uniform `403` before lookup, resource `404` after authorization | [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) |
| DG-04 / DG-15 exact scoring and status/score DB checks | **open.** Conservative score invariant enforced | [match_state_machine.md](match_state_machine.md) |
| DG-05 semantic round identity | **open.** Conservative topology derivation | [match_state_machine.md](match_state_machine.md), [features/bracket_wiring_rules.md](features/bracket_wiring_rules.md) |
| DG-06 soft-delete uniqueness | decided: live-row partial unique indexes | [database_constraint_inventory.md](database_constraint_inventory.md) |
| DG-07 DB-enforced cross-tournament integrity | decided: composite FKs where listed, application validation everywhere | [database_constraint_inventory.md](database_constraint_inventory.md) |
| DG-08 type-5 `other` normalization | **open.** Legacy either-sign semantics documented; explicitly deferred for #4 closeout by [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) | [features/api_financial_ledger.md](features/api_financial_ledger.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) |
| DG-09 credit settlement | **open.** Interim contract decided: independent buckets, no automatic refund or carry-forward; unused-deposit refunds stay manual; explicitly deferred for #4 closeout by [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) | [ADR-0004](adr/0004-represent-billing-credit-in-independent-buckets.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) |
| DG-10 prize-rank automation | decided: manual placement, derived money, mark as paid / void | [ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md), [ADR-0012](adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md); sign-off on [#32](https://github.com/adzkar/badminton-tournament-api/issues/32) |
| DG-11 / DG-23 migrations | decided: forward-only, explicit deployment step | [ADR-0003](adr/0003-use-forward-only-explicit-production-migrations.md), [deployment_runbook.md](deployment_runbook.md) |
| DG-12 JWT lifecycle | decided: stateless JWT, fresh per-request authorization state | [ADR-0006](adr/0006-use-stateless-jwts-with-fresh-authorization-state.md) |
| DG-13 rate limiting | decided: Redis-backed limits on auth and public mutations | [ADR-0007](adr/0007-rate-limit-auth-and-public-mutations.md) |
| DG-14 canonical pair order | decided: player pairs use canonical storage order `player1_id < player2_id` | [database_constraint_inventory.md](database_constraint_inventory.md) |
| DG-16 walkover from `pending` / DG-17 walkover correction | **open.** Current behavior is provisional | [match_state_machine.md](match_state_machine.md) |
| DG-18 shuttle usage | decided: optional walkover `shuttles_used`; usage cost derived, not automated | [ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md) |
| DG-19 correction audit persistence | **open.** Correction audit events are structured logs and metrics only; database-backed persistence is undecided | [match_state_machine.md](match_state_machine.md) |
| DG-20 billing due-date semantics | **open.** Interim contract decided: outstanding-item `due_date` is explicitly `null`; no synthetic current date; explicitly deferred for #4 closeout by [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) | [ADR-0004](adr/0004-represent-billing-credit-in-independent-buckets.md), [features/api_player_billing.md](features/api_player_billing.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) |
| DG-21 deployment topology | decided: reference single-host Docker deployment topology | [ADR-0002](adr/0002-support-single-host-docker-deployment.md), [deployment_runbook.md](deployment_runbook.md) |
| DG-22 success-status compatibility | decided: HTTP 200 for success | [ADR-0005](adr/0005-preserve-http-200-success-compatibility.md) |

## Security and authorization

| Scenario | Type | Reference |
| --- | --- | --- |
| Public registration never yields `admin`/`superadmin` (it is disabled) | Test | `tests/auth_registration_security.rs::public_registration_is_disabled_and_creates_no_user` |
| Seeded test users absent or disabled after migrations | Test | `tests/auth_registration_security.rs::migrations_disable_and_anonymize_known_test_users` |
| Unassigned admin denied billing data | Test | `tests/tournament_authorization_foundation.rs::billing_endpoints_require_assignment_and_path_binding` |
| Unassigned admin denied prize-rank data | Test | `tests/tournament_authorization_foundation.rs::prize_ranks_require_assignment_and_path_binding` |
| Unassigned admin denied community data | Test | `tests/tournament_authorization_foundation.rs::community_list_denies_unassigned_admin_and_hides_binding_mismatch` |
| Unassigned admin denied standings data | Test | `tests/mutation_authorization.rs::group_standings_require_tournament_access_and_path_binding` |
| Failed phase/round restore authorization does not mutate | Test | `tests/mutation_authorization.rs::phase_and_round_restore_authorize_before_mutation` |
| Deleted or demoted users lose access per the token policy | Test | `tests/auth_token_freshness.rs::demotion_takes_effect_on_the_next_authenticated_request` |
| Transaction viewer behavior (no financial access) | Test | `tests/tournament_authorization_foundation.rs::transactions_require_assignment_and_path_binding` |
| Authorization-matrix helper: superadmin, assigned admin, unassigned admin, viewer, anonymous, with side-effect checks | Test | `tests/harness_smoke.rs::authorization_matrix_helper_checks_bodies_and_side_effects` |
| Unassigned direct reads do not leak existence | Test | `tests/tournament_authorization_foundation.rs::unassigned_direct_resource_reads_do_not_leak_existence` |
| Final DG-01 viewer/registration model | Decision | Deferred in [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md). The interim invariant is enforced and tested above. |
| Superadmin `/users` API takes numeric `role_id` instead of role names | Decision | Numeric `role_id` kept, [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md). |
| Rotation of reused test credentials in deployed environments | Non-goal (code) | Owner: operations, #1. This is operational; no test can verify it. |

## SQL injection and malicious search input

| Scenario | Type | Reference |
| --- | --- | --- |
| Injection payloads (`' OR '1'='1`, `DROP TABLE`, quotes, backslashes, Unicode, empty, long) are bound and do not bypass filters or mutate data | Test | `tests/search_security.rs::search_input_is_literal_case_insensitive_and_safely_bound` |
| `%`/`_` treated literally (escaped) on every resource, including phase search | Test | `tests/search_security.rs::phase_search_treats_wildcards_apostrophes_and_injection_payloads_literally` |
| Escaping helper binds rather than embeds | Test | `src/infrastructure/database/search_filters.rs::malicious_input_is_bound_not_embedded_in_sql` |
| Player-pair search binds and escapes | Test | `src/infrastructure/database/sea_player_pair_repository.rs::player_pair_search_escapes_wildcards_before_binding` |
| Case-insensitive user search (the former `.like()` + `to_lowercase` bug) | Test | `tests/search_security.rs::search_input_is_literal_case_insensitive_and_safely_bound` (the `/users?search=USER` case) |

## Public endpoints and auth hardening

| Scenario | Type | Reference |
| --- | --- | --- |
| QR registration: anonymous, viewer, admin, and superadmin behavior is explicit; attributed as `self` versus `admin` | Test | `tests/public_endpoint_policy.rs::public_qr_registration_is_always_player_and_staff_registration_is_attributed` |
| QR link cannot register a player from another tournament | Test | same test (the `other_tournament` → `404` case) |
| Repeated QR registration rejected deterministically (sequential and concurrent) | Test | `tests/public_endpoint_policy.rs::repeated_public_qr_registration_is_rejected_deterministically` (added by this audit) |
| Public responses minimized | Test | `tests/public_endpoint_policy.rs::public_viewer_read_surface_is_unauthenticated_and_minimized` |
| QR throttling | Test | `tests/cors_rate_limiting.rs::qr_registration_rate_limit_uses_player_and_ip_dimension` |
| Password policy (≥12 characters, not whitespace) on every password-setting path | Test | `src/domain/password_policy.rs::password_policy_enforces_character_minimum_and_rejects_whitespace`, `tests/auth_baseline_hardening.rs::superadmin_user_creation_enforces_the_password_policy` |
| Login does not reveal whether an email exists | Test | `tests/auth_baseline_hardening.rs::unknown_email_and_wrong_password_return_the_same_response` |
| Register email-enumeration contract | Decision | Registration is disabled (403), so there is nothing to enumerate. See the DG-01 row above. |
| Login rate limiting without leaking account existence | Test | `tests/cors_rate_limiting.rs::login_rate_limit_uses_email_and_ip_dimension` |
| Logout does not revoke a stateless token (chosen policy) | Test | `tests/auth_token_freshness.rs::logout_does_not_revoke_the_current_stateless_token` ([ADR-0006](adr/0006-use-stateless-jwts-with-fresh-authorization-state.md)) |
| Public second-place-ranking exposure | Decision | Confirmed public in [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md). Inventory enforced by `tests/public_endpoint_policy.rs::public_inventory_excludes_unapproved_resources_and_mutations`. |

## Tournament path/resource mismatch

| Resource | Type | Reference |
| --- | --- | --- |
| Communities, courts, players, groups (create/read/update/delete/restore) | Test | `tests/mutation_authorization.rs::core_nested_resources_enforce_path_binding_and_safe_restore` |
| Player pairs | Test | `tests/mutation_authorization.rs::player_pair_mutations_require_assignment_and_path_binding` |
| Phases, rounds | Test | `tests/mutation_authorization.rs::phase_and_round_restore_authorize_before_mutation` |
| Matches (and child pair/court/round ownership) | Test | `tests/mutation_authorization.rs::match_mutations_enforce_path_binding_and_child_tournament_ownership` |
| Transactions | Test | `tests/tournament_authorization_foundation.rs::transactions_require_assignment_and_path_binding` |
| Prize ranks | Test | `tests/tournament_authorization_foundation.rs::prize_ranks_require_assignment_and_path_binding` |
| Billing player/community IDs | Test | `tests/tournament_authorization_foundation.rs::billing_endpoints_require_assignment_and_path_binding` |
| Player registrations | Test | `tests/public_endpoint_policy.rs::protected_registration_detail_authorizes_before_lookup_and_hides_binding`, `tests/mutation_authorization.rs::protected_registration_delete_authorizes_before_mutation` |
| Group standings (nested group path) | Test | `tests/mutation_authorization.rs::group_standings_require_tournament_access_and_path_binding` |
| Prize configs | Test | `tests/prize_config_and_calculation.rs::prize_config_crud_validation_and_policy` |
| Second-place generation | Test | `tests/mutation_authorization.rs::second_place_generation_requires_admin_role_and_assignment` |

## Match and standings

| Scenario | Type | Reference |
| --- | --- | --- |
| Only semifinal losers enter third place; quarterfinal and final losers never do | Test | `tests/match_third_place_routing.rs::quarterfinal_and_final_losers_never_route_to_third_place` |
| Both semifinal losers take deterministic slots | Test | `tests/match_third_place_routing.rs::semifinal_losers_use_deterministic_slots_regardless_of_completion_order` |
| Knockout matches do not alter group standings | Test | `tests/match_lifecycle_atomicity.rs::knockout_phase_completion_does_not_update_group_standings` |
| Concurrent completion does not double-apply | Test | `tests/match_lifecycle_atomicity.rs::duplicate_concurrent_completion_is_applied_exactly_once`, `::duplicate_group_completion_updates_standings_exactly_once` |
| Invalid scores rejected (conservative invariant) | Test | `tests/match_lifecycle_validation.rs::completion_and_correction_reject_invalid_result_scores` |
| Exact badminton scoring and `points_to_win = NULL` | Gap | Owner: product, #3 (DG-04/DG-15). Conservative invariant only. |
| Head-to-head ignores knockout matches; strict weak ordering | Test | `tests/group_standing_correctness.rs::head_to_head_positions_ignore_knockout_matches_and_handle_mixed_evidence` |
| `list_all_by_tournament` does not truncate at 100 groups | Test | `tests/group_standing_correctness.rs::all_group_standings_include_groups_beyond_repository_page_cap` |
| Second-place ties deterministic; generation atomic | Test | `tests/second_place_ranking_correctness.rs::exact_second_place_ties_are_deterministic_and_eliminated_without_playoff`, `tests/atomic_group_ranking_writes.rs::second_place_replacement_rolls_back_and_preserves_existing_rankings` |
| Correction reverses winner advancement before reapplying | Test | `tests/match_correction_reversal.rs::corrected_semifinal_reverses_completed_and_ongoing_downstream_matches_and_is_repeatable` |
| Correction moves the third-place loser and keeps the sibling's slot | Test | `tests/match_third_place_routing.rs::correction_reroutes_semifinal_loser_without_touching_sibling_slot` |
| Correction recomputes group standings from source matches | Test | `tests/match_correction_reversal.rs::group_correction_recomputes_exact_standings_and_invalidates_rankings_repeatedly` |
| Ongoing/completed downstream matches reset recursively; siblings kept | Test | `tests/match_correction_reversal.rs::multi_level_correction_reverses_transitive_chain_and_preserves_sibling_slots` |
| Rejection only on a documented invariant, without partial state | Test | `tests/match_correction_reversal.rs::inconsistent_downstream_occupant_rejects_without_partial_reversal` |
| Forced commit failure leaves no success | Test | `src/infrastructure/database/match_correction.rs::commit_failure_is_rejected_without_a_success` |
| Concurrent correction/completion | Test | `tests/match_correction_reversal.rs::concurrent_correction_and_downstream_completion_leave_consistent_reset_state` |
| Walkover shuttles captured; omission keeps the stored value; negatives rejected (DG-18) | Test | `tests/match_shuttle_usage_and_prize_review.rs::walkover_without_shuttles_keeps_the_stored_value`, `::negative_shuttles_are_rejected_on_walkover_complete_and_correction` |
| Final/third-place correction surfaces manual prize review (DG-10) | Test | `tests/match_shuttle_usage_and_prize_review.rs::correcting_a_terminal_final_reports_manual_prize_review` |
| Standalone reset commits the row and third-place unroute together, uses deterministic lock ordering, and keeps the sibling loser's slot | Test | `tests/match_third_place_routing.rs::failed_reset_row_write_rolls_back_the_third_place_unroute`, `::reset_unroutes_only_the_source_semifinal_loser_slot`, `::reset_locks_an_earlier_sorting_third_place_row_before_the_source`, `::concurrent_reset_and_completion_do_not_deadlock_or_leave_third_place_routed` |
| Start applies exactly once, never rewrites `started_at`, and never regresses a finished match | Test | `tests/match_start_conditional.rs::concurrent_starts_apply_exactly_once`, `::late_start_does_not_overwrite_started_at`, `::late_start_does_not_regress_a_finished_match`, `::start_rejects_a_slot_cleared_after_the_service_read_without_partial_write` |
| Walkover from `pending` (DG-16) and walkover correction (DG-17) | Gap | Owner: product, #3. Current behavior is provisional and tested in `tests/match_lifecycle_validation.rs::lifecycle_operations_reject_wrong_states`. |
| Singles matches | Non-goal | Owner: product owner. Deferred; the model is doubles-only (player pairs). |

## Billing, ledger, and transactions

| Scenario | Type | Reference |
| --- | --- | --- |
| Partial payments; multiple partials sum | Test | `tests/billing_partial_payments.rs::partial_payments_are_summed_without_negative_outstanding_or_synthetic_due_dates` |
| Overpayment: non-negative outstanding plus explicit per-bucket credit | Test | `tests/billing_partial_payments.rs::overpayments_stay_in_their_buckets_and_positive_other_is_shuttle_overflow`, `::shuttle_overpayment_has_positive_shuttle_credit_without_registration_credit` |
| Credit settlement behavior | Decision | [ADR-0004](adr/0004-represent-billing-credit-in-independent-buckets.md): no automatic refund or carry-forward |
| Fee configuration per tournament | Test | `tests/billing_configured_amounts.rs::billing_amounts_use_each_tournament_financial_configuration` |
| Player with >100 transactions | Test | `tests/billing_aggregates.rs::player_with_more_than_100_transactions_is_calculated_from_complete_aggregates` |
| Community with >100 players; totals independent of pagination | Test | `tests/billing_aggregates.rs::community_billing_summaries_are_complete_independent_of_pages_and_constant_query` |
| Sign matrix for every type (valid accepted; invalid sign or zero rejected) | Test | `tests/transaction_integrity.rs::application_rejects_invalid_type_zero_amount_and_type_sign_conflicts`, `::database_rejects_invalid_transaction_rows_and_accepts_valid_signed_rows`, `src/domain/models/transaction.rs::transaction_sign_rules_follow_the_legacy_type_semantics` |
| Type-5 legacy semantics (DG-08) | Gap | Owner: product, #4. Either-sign legacy semantics are documented in [features/api_financial_ledger.md](features/api_financial_ledger.md) and tested by the sign-matrix row above. Normalization is undecided. |
| Invalid type IDs rejected by the application and the DB | Test | `tests/transaction_integrity.rs::out_of_range_transaction_types_keep_the_documented_wire_contract` |
| Running balance deterministic; no 32-bit truncation | Test | `tests/billing_numeric_regression.rs::same_timestamp_running_balances_use_deterministic_id_order_without_truncation`, `::billing_payment_totals_above_i32_max_are_not_truncated` |
| Prize `net = gross - deduction` enforced | Test | `tests/database_constraints.rs::prize_rank_constraints_enforce_amounts_pair_uniqueness_and_shared_ranks` (`ck_prize_rank_net_amount`) |
| Prize gross from config; deduction = each player's `max(usage_cost - shuttle_paid, 0)` with no partner netting, capped at gross; live on read (ADR-0011/0012/0014) | Test | `tests/prize_config_and_calculation.rs::deduction_is_each_players_unsettled_usage_capped_at_gross_and_live_on_read`, `::joint_third_pairs_each_get_full_amount_and_rank_is_bounded`, `::prize_rank_rejects_client_money_and_unconfigured_rank`; `src/domain/models/shuttle_account.rs` unit tests |
| Concurrent prize creates respect `max_pairs` and pair uniqueness | Test | `tests/prize_config_and_calculation.rs::concurrent_creates_never_exceed_max_pairs`, `::concurrent_creates_for_same_pair_produce_one_row` |
| Mark as paid freezes amounts, writes payout and per-player deduction rows (cash out = net), settles each player's usage; second mark-paid rejected (#32 L3, ADR-0014) | Test | `tests/prize_payout.rs::mark_paid_freezes_values_settles_usage_and_pays_out_net`; split rules in `src/domain/models/prize_rank.rs` unit tests |
| Paid prize rank locked against PUT, DELETE, restore; config and payment changes do not move frozen values; payout rows not editable | Test | `tests/prize_payout.rs::paid_row_is_locked_and_frozen` |
| Void soft-deletes payout rows, restores pre-payout billing and running balance; voided rows cannot be restored individually; re-payment writes fresh rows | Test | `tests/prize_payout.rs::void_restores_billing_and_running_balance_and_guards_restore` |
| Concurrent mark-paid writes once; void racing mark-paid keeps ledger and state consistent | Test | `tests/prize_payout.rs::concurrent_mark_paid_writes_exactly_once`, `::void_racing_mark_paid_keeps_ledger_and_state_consistent` |
| Prize deduction differs from billing's fixed required deposit | Gap | Owner: product, #96. Billing still adds the tournament `shuttle_deposit` to required; the prize deduction ignores it by design (ADR-0014). |
| Player/community/tournament mismatch rejected without leaking | Test | `tests/cross_tournament_integrity.rs::transaction_player_must_belong_to_transaction_tournament`, `tests/tournament_authorization_foundation.rs::billing_endpoints_require_assignment_and_path_binding` |

## Error sanitization

| Scenario | Type | Reference |
| --- | --- | --- |
| DB failures return a generic message and status | Test | `tests/error_hardening.rs::unexpected_postgres_error_response_is_generic` |
| No raw `DbErr`, SQL, constraint names, or DSNs in responses | Test | `src/error.rs::unexpected_database_errors_use_generic_external_message`, `tests/health_endpoints.rs::readiness_fails_generically_and_recovers_when_postgres_connectivity_returns` |
| Server logs redact literals and secrets | Test | `src/error.rs::database_log_message_redacts_quoted_literals`, `src/config.rs::config_debug_output_redacts_secrets`, `src/config.rs::redacted_database_url_hides_password` |
| Constraint-name mappings documented by tests | Test | `tests/error_hardening.rs::postgres_duplicate_sequence_and_pair_constraints_map_to_conflict_errors`, `::postgres_tournament_check_constraints_map_to_friendly_validation_errors`, `::unmapped_postgres_check_constraint_keeps_generic_validation_error` |

## Configuration, CORS, health, and operations

| Scenario | Type | Reference |
| --- | --- | --- |
| `DATABASE_URL` precedence; non-local hosts; malformed config fails with redacted errors | Test | `src/config.rs::database_url_takes_precedence_over_component_variables`, `::component_variables_support_non_localhost_host_and_port`, `::malformed_database_urls_are_rejected` |
| `HOST`/`PORT` honored | Test | `src/config.rs::server_host_and_port_have_defaults_and_can_be_overridden` |
| Weak, short, or example JWT secrets rejected without echoing them | Test | `src/config.rs::jwt_secret_requires_32_bytes_in_every_environment`, `::production_rejects_weak_example_repeated_and_low_entropy_secrets`, `::jwt_secret_rejects_surrounding_whitespace_without_echoing_it` |
| Production CORS rejects wildcard; exact allowlist honored | Test | `src/config.rs::cors_wildcard_is_allowed_only_outside_production`, `tests/cors_rate_limiting.rs::cors_exact_origins_apply_to_health_and_preflight` |
| Rate limiting on auth/public mutations; store failure fails closed | Test | `tests/cors_rate_limiting.rs::logout_and_registration_rate_limits_are_enforced_independently`, `src/api/middleware/rate_limit.rs::middleware_returns_retryable_503_when_store_is_unavailable` |
| Liveness independent of DB; readiness fails generically | Test | `tests/health_endpoints.rs::health_endpoints_are_public_and_not_rate_limited`, `::readiness_fails_generically_and_recovers_when_postgres_connectivity_returns` |
| Migration rollout and rollback | Decision | [ADR-0003](adr/0003-use-forward-only-explicit-production-migrations.md), [deployment_runbook.md](deployment_runbook.md); `tests/database_constraints.rs::query_index_migration_rolls_back_and_reapplies` |

## API and pagination

| Scenario | Type | Reference |
| --- | --- | --- |
| `include_deleted=true` list/count parity | Test | `tests/soft_delete_consistency.rs::admin_list_totals_match_include_deleted_items_across_soft_deletable_resources` |
| Page size capped at 100; `page=0` behaves as `page=1`; past-end page empty with stable total | Test | `tests/pagination_bounds.rs::page_size_is_capped_and_page_zero_and_past_end_pages_are_deterministic` (added by this audit) |
| List metadata reports the effective `page`/`limit`, not the raw request values | Test | `tests/pagination_bounds.rs::list_metadata_reports_effective_page_and_limit` (#90) |
| List and count use the same filters (authorization, soft delete) | Test | `tests/public_endpoint_policy.rs::public_pair_pagination_filters_hidden_rows_before_slicing`, `tests/tournament_authorization_foundation.rs::tournament_detail_matches_list_scoping` |
| Success statuses follow the compatibility policy | Decision | [ADR-0005](adr/0005-preserve-http-200-success-compatibility.md); conflict semantics in `tests/soft_delete_consistency.rs::repeated_deletes_return_conflict_instead_of_not_found` |

## Database integrity and concurrency

| Scenario | Type | Reference |
| --- | --- | --- |
| Concurrent group-member and standing creation cannot duplicate | Test | `tests/database_constraints.rs::concurrent_group_member_and_standing_inserts_cannot_duplicate` |
| Duplicate/reversed player pairs rejected (DG-14 canonical order) | Test | `tests/database_constraints.rs::player_pair_constraints_reject_self_reversed_and_live_duplicates` |
| Forced failure in group creation leaves no orphans | Test | `tests/atomic_group_ranking_writes.rs::group_creation_rolls_back_group_and_members_when_a_member_insert_fails` |
| Forced failure in user creation leaves no partial state | Test | `tests/user_atomic_writes.rs::user_creation_rolls_back_user_when_role_assignment_fails` |
| Failed role update leaves the user's role in place | Test | `tests/user_atomic_writes.rs::role_replacement_rolls_back_user_update_and_preserves_original_role` |
| Cross-tournament reference inserts rejected for each inventory relationship | Test | `tests/cross_tournament_integrity.rs` (11 tests, one per relationship in [database_constraint_inventory.md](database_constraint_inventory.md); `transaction_prize_rank_must_belong_to_transaction_tournament` covers the ADR-0014 payout link) |
| Restore for players, communities, groups, courts, player pairs | Test | `tests/mutation_authorization.rs::core_nested_resources_enforce_path_binding_and_safe_restore`, `tests/soft_delete_consistency.rs::restoring_a_player_pair_respects_live_uniqueness` |
| Constraint violations return sanitized, intentional errors | Test | `tests/error_hardening.rs::postgres_unique_constraint_maps_to_safe_domain_error` |
| Conditional status transitions and standings locks | Test | `tests/concurrency_primitives.rs::conditional_match_status_transition_applies_exactly_once_under_concurrency`, `::inverse_group_standing_results_are_serialized_without_deadlock` |

## Recorded gaps summary

| Gap | Owner | Tracked by |
| --- | --- | --- |
| Billing fixed required deposit vs refundable, variable deposits (prize deduction deliberately differs) | product, #96 | #96 |
| DG-02 QR registration token design (gate open) | product, #1 | #92 |
| DG-01 registration / viewer model (deferred) | product | [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md) |
| Deployed test-credential rotation (pending) | operations, #1 | #1 |
| DG-04/DG-15, DG-05, DG-16, DG-17, DG-19 | product, #3 | interim invariants in [match_state_machine.md](match_state_machine.md) |
| DG-08 type-5 normalization (explicitly deferred by ADR-0014) | product, #4 | [features/api_financial_ledger.md](features/api_financial_ledger.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) |
| DG-09 credit settlement; DG-20 billing due-date semantics (explicitly deferred by ADR-0014) | product, #4 | [ADR-0004](adr/0004-represent-billing-credit-in-independent-buckets.md), [features/api_player_billing.md](features/api_player_billing.md), [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) |
| Singles | product owner | deferred non-goal |
