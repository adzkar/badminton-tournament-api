use axum::{
    extract::{Extension, Path, Query, State},
    response::Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::billing_dto::*;
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::billing_service::BillingService;

// Player Billing Endpoints

pub async fn get_player_outstanding(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<PlayerOutstandingResponse>, AppError> {
    // Validate player exists and belongs to tournament
    let player = billing_service
        .player_repo
        .find_by_id(player_id)
        .await
        .map_err(|_| AppError::PlayerNotFound(player_id))?;

    if player.tournament_id != tournament_id {
        return Err(AppError::PlayerNotFound(player_id));
    }

    // Get player's outstanding billing
    let outstanding = billing_service
        .get_player_outstanding(tournament_id, player_id, player.community_id)
        .await?;

    Ok(Json(PlayerOutstandingResponse { data: outstanding }))
}

pub async fn get_player_receipts(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<PlayerReceiptsResponse>, AppError> {
    // Validate player exists and belongs to tournament
    let player = billing_service
        .player_repo
        .find_by_id(player_id)
        .await
        .map_err(|_| AppError::PlayerNotFound(player_id))?;

    if player.tournament_id != tournament_id {
        return Err(AppError::PlayerNotFound(player_id));
    }

    // Get player's payment receipts
    let receipts = billing_service
        .get_player_receipts(tournament_id, player_id, player.community_id)
        .await?;

    Ok(Json(PlayerReceiptsResponse { data: receipts }))
}

pub async fn get_player_billing_summary(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<PlayerBillingSummaryResponse>, AppError> {
    // Validate player exists and belongs to tournament
    let player = billing_service
        .player_repo
        .find_by_id(player_id)
        .await
        .map_err(|_| AppError::PlayerNotFound(player_id))?;

    if player.tournament_id != tournament_id {
        return Err(AppError::PlayerNotFound(player_id));
    }

    // Get player's billing summary
    let summary = billing_service
        .get_player_billing_summary(tournament_id, player_id, player.community_id)
        .await?;

    Ok(Json(PlayerBillingSummaryResponse { data: summary }))
}

// Community Billing Endpoints

pub async fn get_community_outstanding(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Query(params): Query<CommunityBillingQueryParams>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<CommunityOutstandingResponse>, AppError> {
    // Validate community exists
    let _community = billing_service
        .community_repo
        .find_by_id(community_id)
        .await
        .map_err(|_| AppError::CommunityNotFound(community_id))?;

    // Set default pagination parameters
    let page = params.page.unwrap_or(1);
    let page_size = params.page_size.unwrap_or(20).min(100); // Cap at 100

    // Get community's outstanding billing
    let outstanding = billing_service
        .get_community_outstanding(tournament_id, community_id, page, page_size)
        .await?;

    Ok(Json(CommunityOutstandingResponse { data: outstanding }))
}

pub async fn get_community_receipts(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Query(params): Query<CommunityBillingQueryParams>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<CommunityReceiptsResponse>, AppError> {
    // Validate community exists
    let _community = billing_service
        .community_repo
        .find_by_id(community_id)
        .await
        .map_err(|_| AppError::CommunityNotFound(community_id))?;

    // Set default pagination parameters
    let page = params.page.unwrap_or(1);
    let page_size = params.page_size.unwrap_or(20).min(100); // Cap at 100

    // Get community's payment receipts
    let receipts = billing_service
        .get_community_receipts(tournament_id, community_id, page, page_size)
        .await?;

    Ok(Json(CommunityReceiptsResponse { data: receipts }))
}

pub async fn get_community_billing_summary(
    State(billing_service): State<Arc<BillingService>>,
    Path((tournament_id, community_id)): Path<(Uuid, Uuid)>,
    Extension(_claims): Extension<Claims>,
) -> Result<Json<CommunityBillingSummaryResponse>, AppError> {
    // Validate community exists
    let _community = billing_service
        .community_repo
        .find_by_id(community_id)
        .await
        .map_err(|_| AppError::CommunityNotFound(community_id))?;

    // Get community's billing summary
    let summary = billing_service
        .get_community_billing_summary(tournament_id, community_id)
        .await?;

    Ok(Json(CommunityBillingSummaryResponse { data: summary }))
}
