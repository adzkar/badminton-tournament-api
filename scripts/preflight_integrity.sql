-- Database integrity preflight for WS-02.
--
-- Run this script with psql before writing or deploying constraint migrations:
--   psql "$DATABASE_URL" -v ON_ERROR_STOP=0 -f scripts/preflight_integrity.sql
--
-- The script is read-only. It intentionally continues after errors so a missing
-- or divergent object in one section does not hide later findings. Paste the
-- relevant output into each constraint-migration PR, together with the cleanup
-- decision for any rows returned.

\set ON_ERROR_STOP off

\echo '== 01. Schema identity =='
SELECT current_database() AS database_name, current_schema() AS current_schema, version() AS postgres_version;

\echo '== 02. Physical tables in the current schema =='
SELECT tablename
FROM pg_tables
WHERE schemaname = current_schema()
ORDER BY tablename;

\echo '== 03. Transaction reference shape =='
SELECT table_name, column_name, data_type, udt_name, is_nullable
FROM information_schema.columns
WHERE table_schema = current_schema()
  AND table_name IN ('transaction', 'transaction_type')
ORDER BY table_name, ordinal_position;

\echo '== 04. Existing constraints by physical table =='
SELECT cls.relname AS table_name,
       con.conname AS constraint_name,
       con.contype AS constraint_type,
       pg_get_constraintdef(con.oid) AS definition
FROM pg_constraint con
JOIN pg_class cls ON cls.oid = con.conrelid
JOIN pg_namespace nsp ON nsp.oid = cls.relnamespace
WHERE nsp.nspname = current_schema()
ORDER BY cls.relname, con.conname;

\echo '== 05. Existing secondary indexes =='
SELECT tablename, indexname, indexdef
FROM pg_indexes
WHERE schemaname = current_schema()
ORDER BY tablename, indexname;

\echo '== 06. Row-count baseline =='
SELECT 'users' AS table_name, count(*) AS rows FROM users
UNION ALL SELECT 'roles', count(*) FROM roles
UNION ALL SELECT 'user_roles', count(*) FROM user_roles
UNION ALL SELECT 'tournaments', count(*) FROM tournaments
UNION ALL SELECT 'tournament_admins', count(*) FROM tournament_admins
UNION ALL SELECT 'communities', count(*) FROM communities
UNION ALL SELECT 'players', count(*) FROM players
UNION ALL SELECT 'player_pairs', count(*) FROM player_pairs
UNION ALL SELECT 'courts', count(*) FROM courts
UNION ALL SELECT 'player_registration', count(*) FROM player_registration
UNION ALL SELECT 'groups', count(*) FROM groups
UNION ALL SELECT 'group_members', count(*) FROM group_members
UNION ALL SELECT 'transaction_type', count(*) FROM transaction_type
UNION ALL SELECT 'phase', count(*) FROM phase
UNION ALL SELECT 'round', count(*) FROM round
UNION ALL SELECT 'match', count(*) FROM "match"
UNION ALL SELECT 'group_standing', count(*) FROM group_standing
UNION ALL SELECT 'second_place_ranking', count(*) FROM second_place_ranking
UNION ALL SELECT 'transaction', count(*) FROM "transaction"
UNION ALL SELECT 'prize_rank', count(*) FROM prize_rank
ORDER BY table_name;

\echo '== 07. Distinct enum-like values before choosing CHECK constraints =='
SELECT 'tournaments.status' AS column_name, status AS value, count(*) AS rows
FROM tournaments GROUP BY status
UNION ALL
SELECT 'player_pairs.status', status, count(*) FROM player_pairs GROUP BY status
UNION ALL
SELECT 'match.status', status, count(*) FROM "match" GROUP BY status
UNION ALL
SELECT 'match.next_match_slot', coalesce(next_match_slot, '<null>'), count(*) FROM "match" GROUP BY next_match_slot
UNION ALL
SELECT 'phase.type', type, count(*) FROM phase GROUP BY type
UNION ALL
SELECT 'group_standing.tiebreak_method', coalesce(tiebreak_method, '<null>'), count(*) FROM group_standing GROUP BY tiebreak_method
UNION ALL
SELECT 'second_place_ranking.advancement', coalesce(advancement, '<null>'), count(*) FROM second_place_ranking GROUP BY advancement
UNION ALL
SELECT 'player_registration.registered_by', registered_by, count(*) FROM player_registration GROUP BY registered_by
UNION ALL
SELECT 'transaction.payment_method', payment_method, count(*) FROM "transaction" GROUP BY payment_method
ORDER BY column_name, value;

\echo '== 08. Invalid transaction types =='
SELECT t.id, t.tournament_id, t.player_id, t.transaction_type
FROM "transaction" t
LEFT JOIN transaction_type tt ON tt.id::integer = t.transaction_type
WHERE tt.id IS NULL
ORDER BY t.created_at
LIMIT 50;

\echo '== 09. Invalid transaction payment methods, zero amounts, or type-sign conflicts =='
SELECT id, tournament_id, player_id, transaction_type, payment_method, amount,
       CASE
           WHEN payment_method NOT IN ('transfer', 'cash') THEN 'invalid payment_method'
           WHEN amount = 0 THEN 'zero amount'
           ELSE 'amount sign conflicts with transaction type'
       END AS violation
FROM "transaction"
WHERE payment_method NOT IN ('transfer', 'cash')
   OR amount = 0
   OR NOT (
       (transaction_type IN (1, 2) AND amount > 0) OR
       (transaction_type IN (3, 4) AND amount < 0) OR
       (transaction_type = 5 AND amount <> 0)
   )
ORDER BY created_at
LIMIT 50;

\echo '== 10. Negative tournament financial values or invalid date ordering =='
SELECT id, name, registration_fee, shuttle_deposit, shuttle_price, started_at, ended_at, status,
       CASE
           WHEN registration_fee < 0 THEN 'negative registration_fee'
           WHEN shuttle_deposit < 0 THEN 'negative shuttle_deposit'
           WHEN shuttle_price < 0 THEN 'negative shuttle_price'
           WHEN ended_at IS NOT NULL AND started_at IS NOT NULL AND ended_at < started_at THEN 'ended_at before started_at'
           ELSE 'invalid status'
       END AS violation
FROM tournaments
WHERE registration_fee < 0
   OR shuttle_deposit < 0
   OR shuttle_price < 0
   OR (ended_at IS NOT NULL AND started_at IS NOT NULL AND ended_at < started_at)
   OR status NOT IN ('draft', 'active', 'completed')
ORDER BY created_at
LIMIT 50;

\echo '== 11. Duplicate group members =='
SELECT group_id, pair_id, count(*) AS duplicate_count, array_agg(id ORDER BY id) AS member_ids
FROM group_members
GROUP BY group_id, pair_id
HAVING count(*) > 1
ORDER BY duplicate_count DESC, group_id, pair_id
LIMIT 50;

\echo '== 12. Group-standing duplicates and numeric violations =='
SELECT group_id, pair_id, count(*) AS duplicate_count, array_agg(id ORDER BY id) AS standing_ids
FROM group_standing
GROUP BY group_id, pair_id
HAVING count(*) > 1
ORDER BY duplicate_count DESC, group_id, pair_id
LIMIT 50;

SELECT id, group_id, pair_id, matches_played, wins, losses, pf, pa, pd,
       CASE
           WHEN matches_played < 0 THEN 'negative matches_played'
           WHEN wins < 0 THEN 'negative wins'
           WHEN losses < 0 THEN 'negative losses'
           WHEN pf < 0 THEN 'negative pf'
           WHEN pa < 0 THEN 'negative pa'
           ELSE 'pd does not equal pf - pa'
       END AS violation
FROM group_standing
WHERE matches_played < 0
   OR wins < 0
   OR losses < 0
   OR pf < 0
   OR pa < 0
   OR pd <> pf - pa
ORDER BY group_id, pair_id
LIMIT 50;

\echo '== 13. Second-place ranking duplicates and rank violations =='
SELECT tournament_id, pair_id, count(*) AS duplicate_count, array_agg(id ORDER BY id) AS ranking_ids
FROM second_place_ranking
GROUP BY tournament_id, pair_id
HAVING count(*) > 1
ORDER BY duplicate_count DESC, tournament_id, pair_id
LIMIT 50;

SELECT tournament_id, group_id, count(*) AS duplicate_count, array_agg(id ORDER BY id) AS ranking_ids
FROM second_place_ranking
GROUP BY tournament_id, group_id
HAVING count(*) > 1
ORDER BY duplicate_count DESC, tournament_id, group_id
LIMIT 50;

SELECT tournament_id, rank, count(*) AS duplicate_count, array_agg(id ORDER BY id) AS ranking_ids
FROM second_place_ranking
WHERE rank IS NOT NULL
GROUP BY tournament_id, rank
HAVING count(*) > 1
ORDER BY duplicate_count DESC, tournament_id, rank
LIMIT 50;

SELECT id, tournament_id, pair_id, group_id, rank, 'non-positive rank' AS violation
FROM second_place_ranking
WHERE rank IS NOT NULL AND rank <= 0
ORDER BY tournament_id, rank
LIMIT 50;

\echo '== 14. Player-pair self-pairing, noncanonical ordering, and duplicate combinations =='
SELECT id, tournament_id, player1_id, player2_id, 'self-pairing' AS violation
FROM player_pairs
WHERE player1_id = player2_id
UNION ALL
SELECT id, tournament_id, player1_id, player2_id, 'noncanonical ordering'
FROM player_pairs
WHERE player1_id > player2_id
ORDER BY tournament_id, player1_id, player2_id
LIMIT 100;

SELECT tournament_id,
       LEAST(player1_id, player2_id) AS canonical_player1,
       GREATEST(player1_id, player2_id) AS canonical_player2,
       count(*) FILTER (WHERE deleted_at IS NULL) AS live_count,
       count(*) AS total_count,
       array_agg(id ORDER BY id) AS pair_ids
FROM player_pairs
GROUP BY tournament_id, LEAST(player1_id, player2_id), GREATEST(player1_id, player2_id)
HAVING count(*) FILTER (WHERE deleted_at IS NULL) > 1
ORDER BY live_count DESC, tournament_id
LIMIT 50;

\echo '== 15. Prize-rank uniqueness, rank, and amount violations =='
SELECT tournament_id, rank, count(*) FILTER (WHERE deleted_at IS NULL) AS live_count, array_agg(id ORDER BY id) AS prize_rank_ids
FROM prize_rank
GROUP BY tournament_id, rank
HAVING count(*) FILTER (WHERE deleted_at IS NULL) > 1
ORDER BY live_count DESC, tournament_id, rank
LIMIT 50;

SELECT tournament_id, pair_id, count(*) FILTER (WHERE deleted_at IS NULL) AS live_count, array_agg(id ORDER BY id) AS prize_rank_ids
FROM prize_rank
GROUP BY tournament_id, pair_id
HAVING count(*) FILTER (WHERE deleted_at IS NULL) > 1
ORDER BY live_count DESC, tournament_id, pair_id
LIMIT 50;

SELECT id, tournament_id, pair_id, rank, 'non-positive rank' AS violation
FROM prize_rank
WHERE rank <= 0
ORDER BY tournament_id, rank
LIMIT 50;

SELECT id, tournament_id, pair_id, rank, gross_amount, shuttle_deduction, net_amount,
       CASE
           WHEN gross_amount < 0 THEN 'negative gross_amount'
           WHEN shuttle_deduction < 0 THEN 'negative shuttle_deduction'
           WHEN net_amount < 0 THEN 'negative net_amount'
           ELSE 'net_amount does not equal gross_amount - shuttle_deduction'
       END AS violation
FROM prize_rank
WHERE gross_amount < 0
   OR shuttle_deduction < 0
   OR net_amount < 0
   OR net_amount <> gross_amount - shuttle_deduction
ORDER BY tournament_id, rank
LIMIT 50;

\echo '== 16. Match numeric and simple structural violations =='
SELECT id, tournament_id, round_id, winner_score, loser_score, shuttles_used, points_to_win,
       CASE
           WHEN winner_score < 0 THEN 'negative winner_score'
           WHEN loser_score < 0 THEN 'negative loser_score'
           WHEN shuttles_used < 0 THEN 'negative shuttles_used'
           WHEN points_to_win <= 0 THEN 'non-positive points_to_win'
           ELSE 'unknown numeric violation'
       END AS violation
FROM "match"
WHERE winner_score < 0
   OR loser_score < 0
   OR shuttles_used < 0
   OR (points_to_win IS NOT NULL AND points_to_win <= 0)
ORDER BY tournament_id, id
LIMIT 50;

SELECT id, tournament_id, pair_a_id, pair_b_id, winner_id, loser_id, next_match_id, next_match_slot,
       CASE
           WHEN pair_a_id IS NOT NULL AND pair_b_id IS NOT NULL AND pair_a_id = pair_b_id THEN 'same pair in both slots'
           WHEN winner_id IS NOT NULL AND loser_id IS NOT NULL AND winner_id = loser_id THEN 'winner equals loser'
           WHEN next_match_slot IS NOT NULL AND next_match_slot NOT IN ('pair_a', 'pair_b') THEN 'invalid next_match_slot'
           WHEN next_match_id IS NULL AND next_match_slot IS NOT NULL THEN 'slot without next match'
           WHEN next_match_id IS NOT NULL AND next_match_slot IS NULL THEN 'next match without slot'
           ELSE 'unknown structural violation'
       END AS violation
FROM "match"
WHERE (pair_a_id IS NOT NULL AND pair_b_id IS NOT NULL AND pair_a_id = pair_b_id)
   OR (winner_id IS NOT NULL AND loser_id IS NOT NULL AND winner_id = loser_id)
   OR (next_match_slot IS NOT NULL AND next_match_slot NOT IN ('pair_a', 'pair_b'))
   OR (next_match_id IS NULL AND next_match_slot IS NOT NULL)
   OR (next_match_id IS NOT NULL AND next_match_slot IS NULL)
ORDER BY tournament_id, id
LIMIT 50;

\echo '== 17. Phase/round sequence duplicates among live rows =='
SELECT tournament_id, sequence, count(*) AS live_count, array_agg(id ORDER BY id) AS phase_ids
FROM phase
WHERE deleted_at IS NULL
GROUP BY tournament_id, sequence
HAVING count(*) > 1
ORDER BY live_count DESC, tournament_id, sequence
LIMIT 50;

SELECT phase_id, sequence, count(*) AS live_count, array_agg(id ORDER BY id) AS round_ids
FROM round
WHERE deleted_at IS NULL
GROUP BY phase_id, sequence
HAVING count(*) > 1
ORDER BY live_count DESC, phase_id, sequence
LIMIT 50;

\echo '== 18. Invalid enum-like values against the documented WS-02 sets =='
SELECT 'phase.type' AS column_name, type AS invalid_value, count(*) AS rows
FROM phase
WHERE type NOT IN ('group', 'playoff', 'knockout')
GROUP BY type
UNION ALL
SELECT 'group_standing.tiebreak_method', tiebreak_method, count(*)
FROM group_standing
WHERE tiebreak_method IS NOT NULL AND tiebreak_method NOT IN ('normal', 'arbitrary')
GROUP BY tiebreak_method
UNION ALL
SELECT 'second_place_ranking.advancement', advancement, count(*)
FROM second_place_ranking
WHERE advancement IS NOT NULL AND advancement NOT IN ('direct_knockout', 'playoff', 'eliminated')
GROUP BY advancement
UNION ALL
SELECT 'player_registration.registered_by', registered_by, count(*)
FROM player_registration
WHERE registered_by NOT IN ('self', 'admin', 'superadmin')
GROUP BY registered_by
UNION ALL
SELECT 'player_pairs.status', status, count(*)
FROM player_pairs
WHERE status NOT IN ('active', 'disqualified')
GROUP BY status
UNION ALL
SELECT 'tournaments.status', status, count(*)
FROM tournaments
WHERE status NOT IN ('draft', 'active', 'completed')
GROUP BY status
ORDER BY column_name, invalid_value;

\echo '== 19. Cross-tournament transaction/player violations =='
SELECT t.id AS row_id,
       t.tournament_id AS row_tournament_id,
       p.tournament_id AS referenced_tournament_id,
       t.player_id AS referenced_id
FROM "transaction" t
JOIN players p ON p.id = t.player_id
WHERE p.tournament_id <> t.tournament_id
LIMIT 50;

\echo '== 20. Cross-tournament prize-rank/pair violations =='
SELECT pr.id AS row_id,
       pr.tournament_id AS row_tournament_id,
       pp.tournament_id AS referenced_tournament_id,
       pr.pair_id AS referenced_id
FROM prize_rank pr
JOIN player_pairs pp ON pp.id = pr.pair_id
WHERE pp.tournament_id <> pr.tournament_id
LIMIT 50;

\echo '== 21. Cross-tournament pair/player violations =='
SELECT pp.id AS pair_id,
       pp.tournament_id AS pair_tournament_id,
       p.id AS player_id,
       p.tournament_id AS player_tournament_id,
       CASE WHEN p.id = pp.player1_id THEN 'player1' ELSE 'player2' END AS slot
FROM player_pairs pp
JOIN players p ON p.id IN (pp.player1_id, pp.player2_id)
WHERE p.tournament_id <> pp.tournament_id
LIMIT 50;

\echo '== 22. Cross-tournament player/community violations =='
SELECT p.id AS player_id,
       p.tournament_id AS player_tournament_id,
       c.tournament_id AS community_tournament_id,
       p.community_id
FROM players p
JOIN communities c ON c.id = p.community_id
WHERE c.tournament_id <> p.tournament_id
LIMIT 50;

\echo '== 23. Cross-tournament player-registration/player violations =='
SELECT reg.id AS row_id,
       reg.tournament_id AS row_tournament_id,
       p.tournament_id AS referenced_tournament_id,
       reg.player_id AS referenced_id
FROM player_registration reg
JOIN players p ON p.id = reg.player_id
WHERE p.tournament_id <> reg.tournament_id
LIMIT 50;

\echo '== 24. Cross-tournament group-member/pair violations =='
SELECT gm.id AS row_id,
       g.tournament_id AS group_tournament_id,
       pp.tournament_id AS pair_tournament_id,
       gm.group_id,
       gm.pair_id
FROM group_members gm
JOIN groups g ON g.id = gm.group_id
JOIN player_pairs pp ON pp.id = gm.pair_id
WHERE pp.tournament_id <> g.tournament_id
LIMIT 50;

\echo '== 25. Cross-tournament group-standing/pair violations =='
SELECT gs.id AS row_id,
       g.tournament_id AS group_tournament_id,
       pp.tournament_id AS pair_tournament_id,
       gs.group_id,
       gs.pair_id
FROM group_standing gs
JOIN groups g ON g.id = gs.group_id
JOIN player_pairs pp ON pp.id = gs.pair_id
WHERE pp.tournament_id <> g.tournament_id
LIMIT 50;

\echo '== 26. Cross-tournament second-place pair/group violations =='
SELECT spr.id AS row_id,
       spr.tournament_id AS ranking_tournament_id,
       pp.tournament_id AS pair_tournament_id,
       g.tournament_id AS group_tournament_id,
       spr.pair_id,
       spr.group_id
FROM second_place_ranking spr
JOIN player_pairs pp ON pp.id = spr.pair_id
JOIN groups g ON g.id = spr.group_id
WHERE pp.tournament_id <> spr.tournament_id
   OR g.tournament_id <> spr.tournament_id
LIMIT 50;

\echo '== 27. Cross-tournament match-reference violations =='
SELECT m.id AS match_id,
       m.tournament_id AS match_tournament_id,
       v.violation,
       v.referenced_id,
       v.referenced_tournament_id
FROM "match" m
JOIN LATERAL (
    SELECT 'round belongs to another tournament' AS violation,
           m.round_id AS referenced_id,
           ph.tournament_id AS referenced_tournament_id
    FROM phase ph
    JOIN round r ON r.phase_id = ph.id
    WHERE r.id = m.round_id AND ph.tournament_id <> m.tournament_id
    UNION ALL
    SELECT 'pair_a belongs to another tournament', m.pair_a_id, pp.tournament_id
    FROM player_pairs pp
    WHERE pp.id = m.pair_a_id AND pp.tournament_id <> m.tournament_id
    UNION ALL
    SELECT 'pair_b belongs to another tournament', m.pair_b_id, pp.tournament_id
    FROM player_pairs pp
    WHERE pp.id = m.pair_b_id AND pp.tournament_id <> m.tournament_id
    UNION ALL
    SELECT 'winner belongs to another tournament', m.winner_id, pp.tournament_id
    FROM player_pairs pp
    WHERE pp.id = m.winner_id AND pp.tournament_id <> m.tournament_id
    UNION ALL
    SELECT 'loser belongs to another tournament', m.loser_id, pp.tournament_id
    FROM player_pairs pp
    WHERE pp.id = m.loser_id AND pp.tournament_id <> m.tournament_id
    UNION ALL
    SELECT CASE
               WHEN pa.id IS NULL THEN 'player_a reference is dangling'
               ELSE 'player_a belongs to another tournament'
           END,
           m.player_a_id,
           pa.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN players pa ON pa.id = m.player_a_id
    WHERE m.player_a_id IS NOT NULL
      AND (pa.id IS NULL OR pa.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT CASE
               WHEN pa2.id IS NULL THEN 'player_a2 reference is dangling'
               ELSE 'player_a2 belongs to another tournament'
           END,
           m.player_a2_id,
           pa2.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN players pa2 ON pa2.id = m.player_a2_id
    WHERE m.player_a2_id IS NOT NULL
      AND (pa2.id IS NULL OR pa2.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT CASE
               WHEN pb.id IS NULL THEN 'player_b reference is dangling'
               ELSE 'player_b belongs to another tournament'
           END,
           m.player_b_id,
           pb.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN players pb ON pb.id = m.player_b_id
    WHERE m.player_b_id IS NOT NULL
      AND (pb.id IS NULL OR pb.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT CASE
               WHEN pb2.id IS NULL THEN 'player_b2 reference is dangling'
               ELSE 'player_b2 belongs to another tournament'
           END,
           m.player_b2_id,
           pb2.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN players pb2 ON pb2.id = m.player_b2_id
    WHERE m.player_b2_id IS NOT NULL
      AND (pb2.id IS NULL OR pb2.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT CASE
               WHEN ca.id IS NULL THEN 'community_a reference is dangling'
               ELSE 'community_a belongs to another tournament'
           END,
           m.community_a_id,
           ca.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN communities ca ON ca.id = m.community_a_id
    WHERE m.community_a_id IS NOT NULL
      AND (ca.id IS NULL OR ca.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT CASE
               WHEN cb.id IS NULL THEN 'community_b reference is dangling'
               ELSE 'community_b belongs to another tournament'
           END,
           m.community_b_id,
           cb.tournament_id
    FROM (SELECT 1) AS driver
    LEFT JOIN communities cb ON cb.id = m.community_b_id
    WHERE m.community_b_id IS NOT NULL
      AND (cb.id IS NULL OR cb.tournament_id <> m.tournament_id)
    UNION ALL
    SELECT 'court belongs to another tournament', m.court_id, c.tournament_id
    FROM courts c
    WHERE c.id = m.court_id AND c.tournament_id <> m.tournament_id
    UNION ALL
    SELECT 'next match belongs to another tournament', m.next_match_id, nm.tournament_id
    FROM "match" nm
    WHERE nm.id = m.next_match_id AND nm.tournament_id <> m.tournament_id
) v ON true
LIMIT 100;

\echo '== 28. Live duplicate user emails under DG-06 partial-uniqueness semantics =='
SELECT email,
       count(*) FILTER (WHERE deleted_at IS NULL) AS live_count,
       count(*) AS total_count,
       array_agg(id ORDER BY id) AS user_ids
FROM users
GROUP BY email
HAVING count(*) FILTER (WHERE deleted_at IS NULL) > 1
ORDER BY live_count DESC, email
LIMIT 50;

\echo '== 29. PostgreSQL constraint/index lock planning references =='
SELECT schemaname, tablename, indexname, indexdef
FROM pg_indexes
WHERE schemaname = current_schema()
  AND tablename IN ('transaction', 'match', 'group_members', 'group_standing', 'players', 'player_pairs', 'users', 'prize_rank', 'phase', 'round', 'second_place_ranking')
ORDER BY tablename, indexname;

\echo '== 30. Preflight complete =='
SELECT now() AS completed_at;
