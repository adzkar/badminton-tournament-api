# API Endpoints

## Authentication

- `POST /auth/login` - User login (public)
- `POST /auth/register` - User registration (public)
- `POST /auth/logout` - User logout (authenticated)
- `GET /auth/profile` - Get user profile (authenticated)

## Users

- `POST /users` - Create user (authenticated, superadmin only)
- `GET /users` - List users (authenticated, superadmin only)
- `GET /users/:id` - Get user by ID (authenticated, superadmin only)
- `PUT /users/:id` - Update user (authenticated, superadmin only)
- `DELETE /users/:id` - Soft delete user (authenticated, superadmin only)
- `POST /users/:id/restore` - Restore deleted user (authenticated, superadmin only)

## Roles

- `GET /roles` - List roles (authenticated, superadmin only)

## Tournaments

- `GET /tournaments` - List tournaments (authenticated, superadmin only)
- `GET /tournaments/:id` - Get tournament by ID (authenticated, superadmin only)
- `POST /tournaments` - Create tournament (authenticated, superadmin only)
- `PUT /tournaments/:id` - Update tournament (authenticated, superadmin only)
- `DELETE /tournaments/:id` - Soft delete tournament (authenticated, superadmin only)
- `POST /tournaments/:id/restore` - Restore tournament (authenticated, superadmin only)

## Health Check

- `GET /` - API root message (public)
