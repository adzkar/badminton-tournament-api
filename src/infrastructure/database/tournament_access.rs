use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::error::AppError;
use crate::infrastructure::database::entities::tournament_admins;

/// Checks if a user has admin access to a specific tournament
/// by querying the tournament_admins table
pub async fn check_tournament_access(
    db: &DatabaseConnection,
    user_id: Uuid,
    tournament_id: Uuid,
) -> Result<bool, AppError> {
    let result = tournament_admins::Entity::find()
        .filter(tournament_admins::Column::UserId.eq(user_id))
        .filter(tournament_admins::Column::TournamentId.eq(tournament_id))
        .one(db)
        .await
        .map_err(AppError::from_db_err)?;
    Ok(result.is_some())
}
