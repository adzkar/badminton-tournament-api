use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::user_dto::{UpdateUserDto, UserDetailDto, UserListDto, UserListQueryParams};
use crate::domain::repositories::user_repository::{UserListParams, UserRepository};
use crate::error::{AppError, JsonExtractor};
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
    let total = user_repository
        .count(params.search.as_deref(), params.include_deleted)
        .await?;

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

    let response = ListResponse::new(
        user_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Users retrieved successfully",
        response,
    )))
}

/// GET /users/:id
/// Protected — requires valid Bearer token.
/// Returns a single user by ID with their roles.
pub async fn get_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<UserDetailDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let user = user_repository.find_by_id(id).await?;
    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let user_dto = UserDetailDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        created_at: user.created_at,
        updated_at: user.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "User retrieved successfully",
        user_dto,
    )))
}

/// PUT /users/:id
/// Protected — requires valid Bearer token.
/// Updates a user's name and/or email.
pub async fn update_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<UpdateUserDto>,
) -> Result<Json<SuccessResponse<UserDetailDto>>, AppError> {
    let user = user_repository.update(id, dto.name, dto.email).await?;
    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let user_dto = UserDetailDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        created_at: user.created_at,
        updated_at: user.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "User updated successfully",
        user_dto,
    )))
}

/// DELETE /users/:id
/// Protected — requires valid Bearer token.
/// Soft deletes a user.
pub async fn delete_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    user_repository.delete(id).await?;
    Ok(Json(SuccessResponse::new(
        "User deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /users/:id/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted user.
pub async fn restore_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<UserDetailDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let user = user_repository.restore(id).await?;
    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let user_dto = UserDetailDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        created_at: user.created_at,
        updated_at: user.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "User restored successfully",
        user_dto,
    )))
}
