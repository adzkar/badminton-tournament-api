# API Endpoints

## Authentication

- `POST /auth/login` - User login (public)
- `POST /auth/register` - User registration (public)
- `POST /auth/logout` - User logout (public)
- `GET /auth/profile` - Get user profile (authenticated)

## Users

- `POST /users` - Create user (authenticated, superadmin only)
- `GET /users` - List users (authenticated, superadmin only)
- `GET /users/{id}` - Get user by ID (authenticated, superadmin only)
- `PUT /users/{id}` - Update user (authenticated, superadmin only)
- `DELETE /users/{id}` - Soft delete user (authenticated, superadmin only)
- `POST /users/{id}/restore` - Restore deleted user (authenticated, superadmin only)

## Roles

- `GET /roles` - List roles (authenticated, superadmin only)

## Transaction Types

- `GET /transaction-types` - List transaction types (authenticated, admin and superadmin)
- `GET /transaction-types/{id}` - Get transaction type by ID (authenticated, admin and superadmin)

## Tournaments

- `GET /tournaments` - List tournaments (authenticated, admin and superadmin)
- `GET /tournaments/{id}` - Get tournament by ID (authenticated, admin and superadmin)
- `POST /tournaments` - Create tournament (authenticated, superadmin only)
- `PUT /tournaments/{id}` - Update tournament (authenticated, superadmin only)
- `DELETE /tournaments/{id}` - Soft delete tournament (authenticated, superadmin only)
- `POST /tournaments/{id}/restore` - Restore tournament (authenticated, superadmin only)

## Communities

- `GET /tournaments/{tournament_id}/communities` - List communities (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/communities` - Create community (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/communities/{id}` - Get community by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/communities/{id}` - Update community (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/communities/{id}` - Soft delete community (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/communities/{id}/restore` - Restore deleted community (authenticated, admin and superadmin)

## Courts

- `GET /tournaments/{tournament_id}/courts` - List courts (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/courts` - Create court (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/courts/{id}` - Get court by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/courts/{id}` - Update court (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/courts/{id}` - Soft delete court (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/courts/{id}/restore` - Restore deleted court (authenticated, admin and superadmin)

## Groups

- `GET /tournaments/{tournament_id}/groups` - List groups (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/groups` - Create group (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/groups/{id}` - Get group by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/groups/{id}` - Update group (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/groups/{id}` - Soft delete group (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/groups/{id}/restore` - Restore deleted group (authenticated, admin and superadmin)

## Players

- `GET /tournaments/{tournament_id}/players` - List players (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/players` - Create player (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/players/{id}` - Get player by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/players/{id}` - Update player (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/players/{id}` - Soft delete player (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/players/{id}/restore` - Restore deleted player (authenticated, admin and superadmin)

## Player Pairs

- `GET /tournaments/{tournament_id}/player-pairs` - List player pairs (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/player-pairs` - Create player pair (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/player-pairs/{id}` - Get player pair by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/player-pairs/{id}` - Update player pair (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/player-pairs/{id}` - Soft delete player pair (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/player-pairs/{id}/restore` - Restore deleted player pair (authenticated, admin and superadmin)

## Phases

- `GET /tournaments/{tournament_id}/phases` - List phases (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/phases` - Create phase (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/phases/{id}` - Get phase by ID (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/phases/{id}` - Update phase (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/phases/{id}` - Soft delete phase (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/phases/{id}/restore` - Restore deleted phase (authenticated, admin and superadmin)

## Rounds

- `GET /phases/{phase_id}/rounds` - List rounds (authenticated, admin and superadmin)
- `POST /phases/{phase_id}/rounds` - Create round (authenticated, admin and superadmin)
- `GET /phases/{phase_id}/rounds/{id}` - Get round by ID (authenticated, admin and superadmin)
- `PUT /phases/{phase_id}/rounds/{id}` - Update round (authenticated, admin and superadmin)
- `DELETE /phases/{phase_id}/rounds/{id}` - Soft delete round (authenticated, admin and superadmin)
- `POST /phases/{phase_id}/rounds/{id}/restore` - Restore deleted round (authenticated, admin and superadmin)

## Player Registration

- `GET /tournaments/{tournament_id}/player-registrations/{player_id}` - Get tournament player (public)
- `POST /tournaments/{tournament_id}/player-registrations/{player_id}/register` - Register player (public)
- `GET /tournaments/{tournament_id}/player-registrations` - List tournament players (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register` - Delete registration (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/player-registrations/summary` - Get registration summary (authenticated, admin and superadmin)

## Matches

- `GET /tournaments/{tournament_id}/matches` - List matches (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches` - Create match (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/matches/{id}` - Get match by ID (authenticated, admin and superadmin)
- `PATCH /tournaments/{tournament_id}/matches/{id}` - Update match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches/{id}/seed` - Seed match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches/{id}/start` - Start match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches/{id}/complete` - Complete match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches/{id}/walkover` - Walkover match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/matches/{id}/correct-score` - Correct score of a completed match (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/brackets/generate` - Generate bracket (authenticated, admin and superadmin)

## Group Standings

- `GET /tournaments/{tournament_id}/groups/{group_id}/standings` - Get group standings (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/groups/standings` - Get all group standings (authenticated, admin and superadmin)

## Second Place Rankings

- `GET /tournaments/{tournament_id}/second-place-rankings` - Get second place rankings (public)
- `POST /tournaments/{tournament_id}/second-place-rankings/generate` - Generate second place rankings (authenticated)

## Transactions

- `GET /tournaments/{tournament_id}/transactions` - List transactions (authenticated, admin and superadmin)
- `GET /tournaments/{tournament_id}/transactions/{id}` - Get transaction by ID (authenticated, admin and superadmin)
- `POST /tournaments/{tournament_id}/transactions` - Create transaction (authenticated, admin and superadmin)
- `PUT /tournaments/{tournament_id}/transactions/{id}` - Update transaction (authenticated, admin and superadmin)
- `DELETE /tournaments/{tournament_id}/transactions/{id}` - Soft delete transaction (authenticated, admin and superadmin)

## Health Check

- `GET /` - API root message (public)
