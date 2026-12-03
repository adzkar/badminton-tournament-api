use std::sync::Arc;

use sea_orm::{ConnectionTrait, DatabaseConnection};
use uuid::Uuid;

use crate::error::AppError;
use crate::infrastructure::database::tournament_access::check_tournament_access;
use crate::services::auth_service::Claims;

/// Authenticated principal evaluated by tournament-scoped authorization decisions.
#[derive(Debug, Clone, Copy)]
pub struct TournamentActor {
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

impl TournamentActor {
    /// Build an actor from verified JWT claims, rejecting malformed user identifiers.
    pub fn from_claims(claims: &Claims) -> Result<Self, AppError> {
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;
        Ok(Self {
            user_id: Some(user_id),
            is_superadmin: claims.roles.iter().any(|role| role == "superadmin"),
        })
    }
}

/// Service-level tournament authorization policy backed by the shared `tournament_admins` helper.
///
/// Direct routes pass `Some(path_tournament_id)` to `require_resource_access`. Routes whose
/// tournament is derived from a parent resource pass `None`, which makes the resource tournament
/// the effective tournament without weakening the equality rule for direct routes.
#[derive(Clone)]
pub struct TournamentAccessPolicy {
    db: Arc<DatabaseConnection>,
}

impl TournamentAccessPolicy {
    /// Create a policy using the application's primary database connection.
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// Require tournament access using the policy's primary connection.
    pub async fn require_access(
        &self,
        actor: TournamentActor,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        Self::require_access_with(self.db.as_ref(), actor, tournament_id).await
    }

    /// Require path/resource tournament equality and tournament access using the primary connection.
    pub async fn require_resource_access(
        &self,
        actor: TournamentActor,
        path_tournament_id: Option<Uuid>,
        resource_tournament_id: Uuid,
    ) -> Result<(), AppError> {
        Self::require_resource_access_with(
            self.db.as_ref(),
            actor,
            path_tournament_id,
            resource_tournament_id,
        )
        .await
    }

    /// Require tournament access using any database connection or transaction.
    pub async fn require_access_with(
        connection: &impl ConnectionTrait,
        actor: TournamentActor,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        let user_id = actor.user_id.ok_or(AppError::Forbidden)?;
        if actor.is_superadmin {
            return Ok(());
        }

        if check_tournament_access(connection, user_id, tournament_id).await? {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// Require path/resource tournament equality and tournament access using any connection or transaction.
    pub async fn require_resource_access_with(
        connection: &impl ConnectionTrait,
        actor: TournamentActor,
        path_tournament_id: Option<Uuid>,
        resource_tournament_id: Uuid,
    ) -> Result<(), AppError> {
        if let Some(path_tournament_id) = path_tournament_id {
            if path_tournament_id != resource_tournament_id {
                return Err(AppError::Forbidden);
            }
        }

        Self::require_access_with(connection, actor, resource_tournament_id).await
    }
}
