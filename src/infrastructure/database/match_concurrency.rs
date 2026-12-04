use chrono::Utc;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, QueryFilter, QuerySelect,
};
use uuid::Uuid;

use crate::domain::models::match_model::MatchStatus;
use crate::error::AppError;
use crate::infrastructure::database::entities::r#match as match_entity;

/// Lock one match row with `SELECT ... FOR UPDATE` inside an existing transaction.
///
/// Match lifecycle writers should acquire this lock before performing multi-step
/// read-check-write work so concurrent lifecycle operations are serialized.
pub async fn lock_match_for_update(
    transaction: &DatabaseTransaction,
    id: Uuid,
) -> Result<match_entity::Model, AppError> {
    match_entity::Entity::find_by_id(id)
        .lock_exclusive()
        .one(transaction)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(id))
}

/// Apply a match status transition only while the row has an expected status.
///
/// The update is atomic compare-and-swap primitive: it returns `true` when this
/// caller won the transition and `false` when no row in an expected status was
/// updated. Callers own the domain meaning of a lost race; this helper does not
/// encode match lifecycle rules.
pub async fn transition_match_status(
    connection: &impl ConnectionTrait,
    id: Uuid,
    expected_statuses: &[MatchStatus],
    next_status: MatchStatus,
) -> Result<bool, AppError> {
    if expected_statuses.is_empty() {
        return Ok(false);
    }

    let expected_values = expected_statuses
        .iter()
        .map(MatchStatus::as_str)
        .collect::<Vec<_>>();
    let now: sea_orm::prelude::DateTimeWithTimeZone = Utc::now().into();

    let result = match_entity::Entity::update_many()
        .col_expr(
            match_entity::Column::Status,
            Expr::value(next_status.as_str()),
        )
        .col_expr(match_entity::Column::UpdatedAt, Expr::value(now))
        .filter(match_entity::Column::Id.eq(id))
        .filter(match_entity::Column::Status.is_in(expected_values))
        .exec(connection)
        .await
        .map_err(AppError::from_db_err)?;

    Ok(result.rows_affected == 1)
}
