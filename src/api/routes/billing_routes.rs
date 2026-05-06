use axum::{
    routing::get,
    Router,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::handlers::billing_handler::BillingHandler;

pub fn billing_routes(handler: Arc<BillingHandler>) -> Router {
    Router::new()
        // Player billing routes
        .route(
            "/tournaments/:tournament_id/billing/players/:player_id/outstanding",
            get(BillingHandler::get_player_outstanding),
        )
        .route(
            "/tournaments/:tournament_id/billing/players/:player_id/receipts",
            get(BillingHandler::get_player_receipts),
        )
        .route(
            "/tournaments/:tournament_id/billing/players/:player_id/summary",
            get(BillingHandler::get_player_billing_summary),
        )
        // Community billing routes
        .route(
            "/tournaments/:tournament_id/billing/communities/:community_id/outstanding",
            get(BillingHandler::get_community_outstanding),
        )
        .route(
            "/tournaments/:tournament_id/billing/communities/:community_id/receipts",
            get(BillingHandler::get_community_receipts),
        )
        .route(
            "/tournaments/:tournament_id/billing/communities/:community_id/summary",
            get(BillingHandler::get_community_billing_summary),
        )
        .with_state(handler)
}
