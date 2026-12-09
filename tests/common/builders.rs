use std::sync::LazyLock;

use badminton_tournament_api::domain::models::player_pair::canonical_player_order;
use badminton_tournament_api::infrastructure::database::entities::{
    communities, courts, group_members, group_standing, groups, phase, player_pairs,
    player_registration, players, prize_rank, r#match, roles, round, second_place_ranking,
    tournament_admins, tournament_prize, tournaments, transaction, transaction_type, user_roles,
    users,
};
use chrono::Utc;
use sea_orm::prelude::{Date, DateTimeWithTimeZone};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use uuid::Uuid;

pub const TEST_PASSWORD: &str = "test-password-1234";
static TEST_PASSWORD_HASH: LazyLock<String> = LazyLock::new(|| {
    bcrypt::hash(TEST_PASSWORD, bcrypt::DEFAULT_COST).expect("failed to hash test password")
});

/// Convenience bundle for tests that need a minimal tournament with one active pair.
pub struct TournamentFixture {
    pub tournament: tournaments::Model,
    pub community: communities::Model,
    pub player1: players::Model,
    pub player2: players::Model,
    pub pair: player_pairs::Model,
}

/// Deterministic fixture builder backed by a disposable test database.
pub struct FixtureBuilder<'a> {
    db: &'a DatabaseConnection,
    sequence: u64,
}

impl<'a> FixtureBuilder<'a> {
    /// Create a builder whose generated names and emails are deterministic within one test.
    pub fn new(db: &'a DatabaseConnection) -> Self {
        Self { db, sequence: 0 }
    }

    fn next_sequence(&mut self) -> u64 {
        self.sequence += 1;
        self.sequence
    }

    /// Insert a user and assign the named seeded role.
    pub async fn user(&mut self, role_name: &str) -> users::Model {
        let sequence = self.next_sequence();
        let role = roles::Entity::find()
            .filter(roles::Column::Name.eq(role_name))
            .one(self.db)
            .await
            .expect("failed to load role")
            .unwrap_or_else(|| panic!("seeded role {role_name} missing"));

        let user = users::ActiveModel {
            id: Set(Uuid::new_v4()),
            name: Set(format!("User {sequence}")),
            email: Set(format!("user-{sequence}@test.local")),
            password_hash: Set(TEST_PASSWORD_HASH.clone()),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert user");

        user_roles::ActiveModel {
            user_id: Set(user.id),
            role_id: Set(role.id),
        }
        .insert(self.db)
        .await
        .expect("failed to assign user role");

        user
    }

    /// Insert a superadmin user.
    pub async fn superadmin(&mut self) -> users::Model {
        self.user("superadmin").await
    }

    /// Insert an admin user that is not assigned to any tournament.
    pub async fn unassigned_admin(&mut self) -> users::Model {
        self.user("admin").await
    }

    /// Insert an admin user and assign them to the supplied tournament.
    pub async fn admin_for_tournament(&mut self, tournament_id: Uuid) -> users::Model {
        let user = self.user("admin").await;
        self.tournament_admin(tournament_id, user.id).await;
        user
    }

    /// Insert a viewer user.
    pub async fn viewer(&mut self) -> users::Model {
        self.user("viewer").await
    }

    /// Insert a tournament-admin assignment row.
    pub async fn tournament_admin(
        &mut self,
        tournament_id: Uuid,
        user_id: Uuid,
    ) -> tournament_admins::Model {
        tournament_admins::ActiveModel {
            tournament_id: Set(tournament_id),
            user_id: Set(user_id),
            granted_at: Set(now()),
        }
        .insert(self.db)
        .await
        .expect("failed to insert tournament admin")
    }

    /// Insert an active tournament with deterministic finance and date defaults.
    pub async fn tournament(&mut self, created_by: Option<Uuid>) -> tournaments::Model {
        let sequence = self.next_sequence();
        self.tournament_named(format!("Tournament {sequence}"), created_by)
            .await
    }

    /// Insert an active tournament with caller-controlled financial settings.
    pub async fn tournament_with_finances(
        &mut self,
        created_by: Option<Uuid>,
        registration_fee: i32,
        shuttle_deposit: i32,
        shuttle_price: i32,
    ) -> tournaments::Model {
        let sequence = self.next_sequence();
        self.insert_tournament(
            format!("Tournament {sequence}"),
            created_by,
            registration_fee,
            shuttle_deposit,
            shuttle_price,
        )
        .await
    }

    /// Insert an active tournament with a caller-controlled name.
    pub async fn tournament_named(
        &mut self,
        name: impl Into<String>,
        created_by: Option<Uuid>,
    ) -> tournaments::Model {
        self.insert_tournament(name, created_by, 100_000, 50_000, 15_000)
            .await
    }

    async fn insert_tournament(
        &self,
        name: impl Into<String>,
        created_by: Option<Uuid>,
        registration_fee: i32,
        shuttle_deposit: i32,
        shuttle_price: i32,
    ) -> tournaments::Model {
        tournaments::ActiveModel {
            id: Set(Uuid::new_v4()),
            name: Set(name.into()),
            started_at: Set(Some(date(2026, 1, 1))),
            ended_at: Set(Some(date(2026, 1, 7))),
            registration_fee: Set(registration_fee),
            shuttle_deposit: Set(shuttle_deposit),
            shuttle_price: Set(shuttle_price),
            status: Set("active".to_string()),
            created_by: Set(created_by),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert tournament")
    }

    /// Insert a community in a tournament.
    pub async fn community(&mut self, tournament_id: Uuid) -> communities::Model {
        let sequence = self.next_sequence();
        communities::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(format!("Community {sequence}")),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert community")
    }

    /// Insert a player in a tournament community.
    pub async fn player(&mut self, tournament_id: Uuid, community_id: Uuid) -> players::Model {
        let sequence = self.next_sequence();
        self.insert_player(
            tournament_id,
            community_id,
            format!("Player {sequence}"),
            sequence,
        )
        .await
    }

    /// Insert a player with a caller-controlled name.
    pub async fn player_named(
        &mut self,
        tournament_id: Uuid,
        community_id: Uuid,
        name: impl Into<String>,
    ) -> players::Model {
        let sequence = self.next_sequence();
        self.insert_player(tournament_id, community_id, name.into(), sequence)
            .await
    }

    async fn insert_player(
        &mut self,
        tournament_id: Uuid,
        community_id: Uuid,
        name: String,
        sequence: u64,
    ) -> players::Model {
        players::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            community_id: Set(community_id),
            name: Set(name),
            phone: Set(Some(format!("+6200000000{sequence:02}"))),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert player")
    }

    /// Insert an active player pair.
    pub async fn player_pair(
        &mut self,
        tournament_id: Uuid,
        player1_id: Uuid,
        player2_id: Uuid,
    ) -> player_pairs::Model {
        let (player1_id, player2_id) = canonical_player_order(player1_id, player2_id);
        player_pairs::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            player1_id: Set(player1_id),
            player2_id: Set(player2_id),
            status: Set("active".to_string()),
            notes: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert player pair")
    }

    /// Insert a player registration recorded as a player self-check-in.
    pub async fn player_registration(
        &mut self,
        tournament_id: Uuid,
        player_id: Uuid,
    ) -> player_registration::Model {
        player_registration::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            player_id: Set(player_id),
            registered_at: Set(now()),
            registered_by: Set("self".to_string()),
            device_info: Set(Some("test-fixture".to_string())),
        }
        .insert(self.db)
        .await
        .expect("failed to insert player registration")
    }

    /// Insert a court in a tournament.
    pub async fn court(&mut self, tournament_id: Uuid) -> courts::Model {
        let sequence = self.next_sequence();
        courts::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(format!("Court {sequence}")),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert court")
    }

    /// Insert a group-stage phase in a tournament.
    pub async fn phase(&mut self, tournament_id: Uuid) -> phase::Model {
        let sequence = self.next_sequence();
        phase::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            r#type: Set("group".to_string()),
            name: Set(format!("Phase {sequence}")),
            sequence: Set(sequence as i16),
            deleted_at: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            second_place_slots: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert phase")
    }

    /// Insert a group-stage phase with a caller-controlled name.
    pub async fn phase_named(
        &mut self,
        tournament_id: Uuid,
        name: impl Into<String>,
    ) -> phase::Model {
        let sequence = self.next_sequence();
        phase::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            r#type: Set("group".to_string()),
            name: Set(name.into()),
            sequence: Set(sequence as i16),
            deleted_at: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            second_place_slots: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert named phase")
    }

    /// Insert a knockout phase with a caller-controlled number of second-place slots.
    pub async fn knockout_phase(
        &mut self,
        tournament_id: Uuid,
        second_place_slots: i16,
    ) -> phase::Model {
        let sequence = self.next_sequence();
        phase::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            r#type: Set("knockout".to_string()),
            name: Set(format!("Knockout Phase {sequence}")),
            sequence: Set(sequence as i16),
            deleted_at: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            second_place_slots: Set(Some(second_place_slots)),
        }
        .insert(self.db)
        .await
        .expect("failed to insert knockout phase")
    }

    /// Insert an active playoff phase.
    pub async fn playoff_phase(&mut self, tournament_id: Uuid) -> phase::Model {
        let sequence = self.next_sequence();
        phase::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            r#type: Set("playoff".to_string()),
            name: Set(format!("Playoff {sequence}")),
            sequence: Set(sequence as i16),
            deleted_at: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            second_place_slots: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert playoff phase")
    }

    /// Insert a round in a phase.
    pub async fn round(&mut self, phase_id: Uuid) -> round::Model {
        let sequence = self.next_sequence();
        round::ActiveModel {
            id: Set(Uuid::new_v4()),
            phase_id: Set(phase_id),
            name: Set(format!("Round {sequence}")),
            sequence: Set(sequence as i16),
            deleted_at: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
        }
        .insert(self.db)
        .await
        .expect("failed to insert round")
    }

    /// Insert a group in a tournament.
    pub async fn group(&mut self, tournament_id: Uuid) -> groups::Model {
        let sequence = self.next_sequence();
        groups::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(format!("Group {sequence}")),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert group")
    }

    /// Insert a group membership for a pair.
    pub async fn group_member(&mut self, group_id: Uuid, pair_id: Uuid) -> group_members::Model {
        group_members::ActiveModel {
            id: Set(Uuid::new_v4()),
            group_id: Set(group_id),
            pair_id: Set(pair_id),
        }
        .insert(self.db)
        .await
        .expect("failed to insert group member")
    }

    /// Insert zeroed group-standing statistics for a pair.
    pub async fn group_standing(&mut self, group_id: Uuid, pair_id: Uuid) -> group_standing::Model {
        group_standing::ActiveModel {
            id: Set(Uuid::new_v4()),
            group_id: Set(group_id),
            pair_id: Set(pair_id),
            matches_played: Set(0),
            wins: Set(0),
            losses: Set(0),
            pf: Set(0),
            pa: Set(0),
            pd: Set(0),
            position: Set(None),
            tiebreak_method: Set(None),
            updated_at: Set(now()),
        }
        .insert(self.db)
        .await
        .expect("failed to insert group standing")
    }

    /// Insert a pending match in a round.
    pub async fn match_(
        &mut self,
        tournament_id: Uuid,
        round_id: Uuid,
        pair_a_id: Option<Uuid>,
        pair_b_id: Option<Uuid>,
    ) -> r#match::Model {
        r#match::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            round_id: Set(round_id),
            pair_a_id: Set(pair_a_id),
            pair_b_id: Set(pair_b_id),
            winner_id: Set(None),
            loser_id: Set(None),
            next_match_id: Set(None),
            next_match_slot: Set(None),
            court_id: Set(None),
            points_to_win: Set(Some(21)),
            shuttles_used: Set(None),
            scheduled_at: Set(None),
            started_at: Set(None),
            completed_at: Set(None),
            status: Set("pending".to_string()),
            walkover_reason: Set(None),
            player_a_id: Set(None),
            player_a2_id: Set(None),
            player_b_id: Set(None),
            player_b2_id: Set(None),
            community_a_id: Set(None),
            community_b_id: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
            winner_score: Set(None),
            loser_score: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert match")
    }

    /// Return the seeded transaction type ID for a stable transaction type name.
    pub async fn transaction_type_id(&mut self, name: &str) -> i16 {
        transaction_type::Entity::find()
            .filter(transaction_type::Column::Name.eq(name))
            .one(self.db)
            .await
            .expect("failed to load transaction type")
            .unwrap_or_else(|| panic!("seeded transaction type {name} missing"))
            .id
    }

    /// Insert a transaction using a seeded transaction type.
    pub async fn transaction(
        &mut self,
        tournament_id: Uuid,
        player_id: Uuid,
        transaction_type: i16,
        created_by: Uuid,
    ) -> transaction::Model {
        self.transaction_with_amount(
            tournament_id,
            player_id,
            transaction_type,
            100_000,
            created_by,
        )
        .await
    }

    /// Insert a transaction with a caller-controlled amount using a seeded transaction type.
    pub async fn transaction_with_amount(
        &mut self,
        tournament_id: Uuid,
        player_id: Uuid,
        transaction_type: i16,
        amount: i32,
        created_by: Uuid,
    ) -> transaction::Model {
        transaction::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            player_id: Set(player_id),
            transaction_type: Set(transaction_type),
            payment_method: Set("cash".to_string()),
            amount: Set(amount),
            notes: Set(None),
            transacted_at: Set(date(2026, 1, 2)),
            created_by: Set(created_by),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
            prize_rank_id: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert transaction")
    }

    /// Insert a prize-rank row for a pair.
    pub async fn prize_rank(&mut self, tournament_id: Uuid, pair_id: Uuid) -> prize_rank::Model {
        prize_rank::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            rank: Set(1),
            pair_id: Set(pair_id),
            gross_amount: Set(100_000),
            shuttle_deduction: Set(0),
            net_amount: Set(100_000),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
            paid_at: Set(None),
            paid_by: Set(None),
            voided_at: Set(None),
            voided_by: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert prize rank")
    }

    /// Insert a live prize configuration for one tournament rank.
    pub async fn tournament_prize(
        &mut self,
        tournament_id: Uuid,
        rank: i32,
        amount: i32,
        max_pairs: i32,
    ) -> tournament_prize::Model {
        tournament_prize::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            rank: Set(rank),
            amount: Set(amount),
            max_pairs: Set(max_pairs),
            created_at: Set(now()),
            updated_at: Set(now()),
            deleted_at: Set(None),
        }
        .insert(self.db)
        .await
        .expect("failed to insert tournament prize")
    }

    /// Insert a second-place ranking row for a pair and group.
    pub async fn second_place_ranking(
        &mut self,
        tournament_id: Uuid,
        pair_id: Uuid,
        group_id: Uuid,
    ) -> second_place_ranking::Model {
        second_place_ranking::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            pair_id: Set(pair_id),
            group_id: Set(group_id),
            rank: Set(Some(1)),
            advancement: Set(Some("playoff".to_string())),
            updated_at: Set(now()),
        }
        .insert(self.db)
        .await
        .expect("failed to insert second-place ranking")
    }

    /// Insert a tournament, community, two players, and their active pair.
    pub async fn tournament_with_pair(&mut self, created_by: Option<Uuid>) -> TournamentFixture {
        let tournament = self.tournament(created_by).await;
        let community = self.community(tournament.id).await;
        let player1 = self.player(tournament.id, community.id).await;
        let player2 = self.player(tournament.id, community.id).await;
        let pair = self
            .player_pair(tournament.id, player1.id, player2.id)
            .await;

        TournamentFixture {
            tournament,
            community,
            player1,
            player2,
            pair,
        }
    }
}

fn now() -> DateTimeWithTimeZone {
    Utc::now().into()
}

fn date(year: i32, month: u32, day: u32) -> Date {
    Date::from_ymd_opt(year, month, day).expect("invalid fixture date")
}
