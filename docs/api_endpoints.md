# API Endpoints

## Authentication

- `POST /auth/login` - User login (public)
- `POST /auth/register` - User registration (public)
- `POST /auth/logout` - User logout (public)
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

- `GET /tournaments` - List tournaments (authenticated, admin and superadmin)
- `GET /tournaments/:id` - Get tournament by ID (authenticated, admin and superadmin)
- `POST /tournaments` - Create tournament (authenticated, superadmin only)
- `PUT /tournaments/:id` - Update tournament (authenticated, superadmin only)
- `DELETE /tournaments/:id` - Soft delete tournament (authenticated, superadmin only)
- `POST /tournaments/:id/restore` - Restore tournament (authenticated, superadmin only)

## Communities

- `GET /communities` - List communities (authenticated, admin and superadmin)
- `POST /communities` - Create community (authenticated, admin and superadmin)
- `GET /communities/:id` - Get community by ID (authenticated, admin and superadmin)
- `PUT /communities/:id` - Update community (authenticated, admin and superadmin)
- `DELETE /communities/:id` - Soft delete community (authenticated, admin and superadmin)
- `POST /communities/:id/restore` - Restore deleted community (authenticated, admin and superadmin)

## Courts

- `GET /courts` - List courts (authenticated, admin and superadmin)
- `POST /courts` - Create court (authenticated, admin and superadmin)
- `GET /courts/:id` - Get court by ID (authenticated, admin and superadmin)
- `PUT /courts/:id` - Update court (authenticated, admin and superadmin)
- `DELETE /courts/:id` - Soft delete court (authenticated, admin and superadmin)
- `POST /courts/:id/restore` - Restore deleted court (authenticated, admin and superadmin)

## Players

- `GET /players` - List players (authenticated, admin and superadmin)
- `POST /players` - Create player (authenticated, admin and superadmin)
- `GET /players/:id` - Get player by ID (authenticated, admin and superadmin)
- `PUT /players/:id` - Update player (authenticated, admin and superadmin)
- `DELETE /players/:id` - Soft delete player (authenticated, admin and superadmin)
- `POST /players/:id/restore` - Restore deleted player (authenticated, admin and superadmin)

## Player Pairs

- `GET /player_pairs` - List player pairs (authenticated, admin and superadmin)
- `POST /player_pairs` - Create player pair (authenticated, admin and superadmin)
- `GET /player_pairs/:id` - Get player pair by ID (authenticated, admin and superadmin)
- `PUT /player_pairs/:id` - Update player pair (authenticated, admin and superadmin)
- `DELETE /player_pairs/:id` - Soft delete player pair (authenticated, admin and superadmin)
- `POST /player_pairs/:id/restore` - Restore deleted player pair (authenticated, admin and superadmin)

## Player Registration

- `GET /tournaments/:tournament_id/players/:player_id` - Get tournament player (public)
- `POST /tournaments/:tournament_id/players/:player_id/register` - Register player (public)
- `GET /tournaments/:tournament_id/players` - List tournament players (authenticated, admin and superadmin)
- `DELETE /tournaments/:tournament_id/players/:player_id/register` - Delete registration (authenticated, admin and superadmin)
- `GET /tournaments/:tournament_id/registrations/summary` - Get registration summary (authenticated, admin and superadmin)

## Health Check

- `GET /` - API root message (public)
