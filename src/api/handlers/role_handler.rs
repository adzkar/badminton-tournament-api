use axum::{
    extract::{Extension, Query, State},
    Json,
};
use std::sync::Arc;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::role_dto::{RoleListDto, RoleListQueryParams};
use crate::domain::repositories::role_repository::{RoleListParams, RoleRepository};
use crate::error::AppError;
use crate::services::auth_service::Claims;

/// GET /roles
/// Protected — requires valid Bearer token.
/// Returns a paginated list of roles.
pub async fn list_roles(
    State(role_repository): State<Arc<dyn RoleRepository>>,
    Extension(_claims): Extension<Claims>,
    Query(params): Query<RoleListQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<RoleListDto>>>, AppError> {
    let list_params = RoleListParams {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
    };

    let roles = role_repository.list(list_params.clone()).await?;
    let total = role_repository.count(params.search.as_deref()).await?;

    let role_dtos: Vec<RoleListDto> = roles
        .into_iter()
        .map(|r| RoleListDto {
            id: r.id,
            name: r.name,
        })
        .collect();

    let response = ListResponse::new(
        role_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Roles retrieved successfully",
        response,
    )))
}
