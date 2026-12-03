use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::user_dto::{CreateUserDto, UpdateUserDto, UserDto, UserQueryParams};
use crate::domain::password_policy::validate_password_strength;
use crate::domain::repositories::user_repository::{UserListParams, UserRepository};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::password_service::hash_password;

/// POST /users
/// Protected — requires superadmin role.
/// Creates a new user with a role and optionally assigns tournament admin privileges.
pub async fn create_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    JsonExtractor(dto): JsonExtractor<CreateUserDto>,
) -> Result<Json<SuccessResponse<UserDto>>, AppError> {
    let CreateUserDto {
        name,
        email,
        password,
        role_id,
        tournament_ids,
    } = dto;
    validate_password_strength(&password)?;
    let password_hash = hash_password(password).await?;

    let user = user_repository.create(email, password_hash, name).await?;

    user_repository.assign_role(user.id, role_id).await?;

    if let Some(tournament_ids) = tournament_ids {
        if !tournament_ids.is_empty() {
            user_repository
                .assign_tournament_admins(user.id, tournament_ids)
                .await?;
        }
    }

    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let tournament_ids = user_repository
        .find_tournament_ids_by_user_id(user.id)
        .await?;

    let user_dto = UserDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        tournament_ids,
        created_at: user.created_at,
        updated_at: user.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "User created successfully",
        user_dto,
    )))
}

/// GET /users
/// Protected — requires valid Bearer token.
/// Returns a paginated list of users with their roles.
pub async fn list_users(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Query(params): Query<UserQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<UserDto>>>, AppError> {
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

    let mut user_dtos: Vec<UserDto> = Vec::new();

    for user in users {
        let roles = user_repository.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

        let tournament_ids = user_repository
            .find_tournament_ids_by_user_id(user.id)
            .await?;

        user_dtos.push(UserDto {
            id: user.id,
            name: user.name,
            email: user.email,
            roles: role_names,
            tournament_ids,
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
) -> Result<Json<SuccessResponse<UserDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let user = user_repository.find_by_id(id).await?;
    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let tournament_ids = user_repository
        .find_tournament_ids_by_user_id(user.id)
        .await?;

    let user_dto = UserDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        tournament_ids,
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
/// Updates a user's name, email, and/or tournament admin assignments.
pub async fn update_user(
    State(user_repository): State<Arc<dyn UserRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<UpdateUserDto>,
) -> Result<Json<SuccessResponse<UserDto>>, AppError> {
    let user = user_repository.update(id, dto.name, dto.email).await?;

    if let Some(role_id) = dto.role_id {
        user_repository.update_role(user.id, role_id).await?;
    }

    if let Some(tournament_ids) = dto.tournament_ids {
        // First, remove all existing tournament admin assignments for this user
        // This is a simple approach - replace all assignments with the new list
        // For a more sophisticated approach, we would diff the lists
        user_repository
            .remove_all_tournament_admins(user.id)
            .await?;

        // Then assign the new tournament admin assignments
        if !tournament_ids.is_empty() {
            user_repository
                .assign_tournament_admins(user.id, tournament_ids)
                .await?;
        }
    }

    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let tournament_ids = user_repository
        .find_tournament_ids_by_user_id(user.id)
        .await?;

    let user_dto = UserDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        tournament_ids,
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
) -> Result<Json<SuccessResponse<UserDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let user = user_repository.restore(id).await?;
    let roles = user_repository.find_roles_by_user_id(user.id).await?;
    let role_names: Vec<String> = roles.into_iter().map(|r| r.name).collect();

    let tournament_ids = user_repository
        .find_tournament_ids_by_user_id(user.id)
        .await?;

    let user_dto = UserDto {
        id: user.id,
        name: user.name,
        email: user.email,
        roles: role_names,
        tournament_ids,
        created_at: user.created_at,
        updated_at: user.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "User restored successfully",
        user_dto,
    )))
}
