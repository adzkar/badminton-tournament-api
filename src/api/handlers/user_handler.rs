use axum::{extract::Query, extract::State, Extension, Json};
use std::sync::Arc;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::user_dto::{UserListDto, UserListQueryParams};
use crate::domain::repositories::user_repository::{UserListParams, UserRepository};
use crate::error::AppError;
use crate::services::auth_service::Claims;

/// GET /users
/// Protected — requires valid Bearer token.
/// Returns a paginated list of users with their roles.
pub async fn list_users(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Query(params): Query<UserListQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<UserListDto>>>, AppError> {
    let list_params = UserListParams {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
    };

    let users = user_repository.list(list_params.clone()).await?;
    let total = user_repository.count(params.search.as_deref()).await?;

    let mut user_dtos: Vec<UserListDto> = Vec::new();

    for user in users {
        let roles = user_repository.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

        user_dtos.push(UserListDto {
            id: user.id,
            name: user.name,
            email: user.email,
            roles: role_names,
            created_at: user.created_at,
            updated_at: user.updated_at,
        });
    }

    let response = ListResponse::new(user_dtos, total as i64, params.page as i64, params.page_size as i64);
    Ok(Json(SuccessResponse::new("Users retrieved successfully", response)))
}
