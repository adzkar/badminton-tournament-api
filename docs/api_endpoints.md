# API Endpoints

## Authentication

- `POST /auth/login` - User login
- `POST /auth/register` - User registration
- `POST /auth/logout` - User logout
- `GET /auth/profile` - Get user profile (authenticated)

## Users

- `GET /users` - List users (authenticated)
- `GET /users/:id` - Get user by ID (authenticated)
- `PUT /users/:id` - Update user (authenticated, admin+)
- `DELETE /users/:id` - Soft delete user (authenticated, admin+)
- `POST /users/:id/restore` - Restore deleted user (authenticated, admin+)

## Roles

- `GET /roles` - List roles (authenticated)

## Tournaments

- `GET /tournaments` - List tournaments (authenticated, superadmin only)
- `GET /tournaments/:id` - Get tournament by ID (authenticated, superadmin only)
- `POST /tournaments` - Create tournament (authenticated, superadmin only)
- `PUT /tournaments/:id` - Update tournament (authenticated, superadmin only)
- `DELETE /tournaments/:id` - Soft delete tournament (authenticated, superadmin only)
- `POST /tournaments/:id/restore` - Restore tournament (authenticated, superadmin only)

## Health Check

- `GET /` - API root message
