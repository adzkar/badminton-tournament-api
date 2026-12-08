use axum::{
    extract::{Extension, Path, Query, State},
    response::Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::billing_dto::*;
use crate::domain::pagination;
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::billing_service::{BillingOperationContext, BillingService};
use crate::services::tournament_access_policy::TournamentActor;

fn operation_context(
    tournament_id: Uuid,
    claims: &Claims,
) -> Result<BillingOperationContext, AppError> {
    Ok(BillingOperationContext {
        tournament_id,
        actor: TournamentActor::from_claims(claims)?,
    })
}

fn normalized_page_params(params: &CommunityBillingQueryParams) -> (u64, u64) {
    pagination::normalize(params.page.unwrap_or(1), params.page_size.unwrap_or(20))
}

// Player Billing Endpoints

pub async fn get_player_outstanding(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<PlayerOutstandingResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let outstanding = billing_service
        .get_player_outstanding(context, player_id)
        .await?;

    Ok(Json(PlayerOutstandingResponse { data: outstanding }))
}

pub async fn get_player_receipts(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<PlayerReceiptsResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let receipts = billing_service
        .get_player_receipts(context, player_id)
        .await?;

    Ok(Json(PlayerReceiptsResponse { data: receipts }))
}

pub async fn get_player_billing_summary(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<PlayerBillingSummaryResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let summary = billing_service
        .get_player_billing_summary(context, player_id)
        .await?;

    Ok(Json(PlayerBillingSummaryResponse { data: summary }))
}

// Community Billing Endpoints

pub async fn get_community_outstanding(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Query(params): Query<CommunityBillingQueryParams>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<CommunityOutstandingResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let (page, page_size) = normalized_page_params(&params);
    let outstanding = billing_service
        .get_community_outstanding(context, community_id, page, page_size)
        .await?;

    Ok(Json(CommunityOutstandingResponse { data: outstanding }))
}

pub async fn get_community_receipts(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Query(params): Query<CommunityBillingQueryParams>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<CommunityReceiptsResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let (page, page_size) = normalized_page_params(&params);
    let receipts = billing_service
        .get_community_receipts(context, community_id, page, page_size)
        .await?;

    Ok(Json(CommunityReceiptsResponse { data: receipts }))
}

pub async fn get_community_billing_summary(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<CommunityBillingSummaryResponse>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let summary = billing_service
        .get_community_billing_summary(context, community_id)
        .await?;

    Ok(Json(CommunityBillingSummaryResponse { data: summary }))
}
