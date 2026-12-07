# Role-Based Access Control (RBAC) System

## Overview

The Badminton Tournament API implements a three-tier role-based permission system to control access to different endpoints based on user roles.

## Roles

The system defines three roles with different access levels:

### 1. superadmin

- **ID**: 1
- **Access**: Tournaments and users management
- **Use Case**: System administrators who manage tournaments and users

### 2. admin

- **ID**: 2
- **Access**: Auth endpoints + assigned tournaments (contextual)
- **Use Case**: Administrative users who can manage specific tournaments they are assigned to via the `tournament_admins` junction table

### 3. viewer

- **ID**: 3
- **Access**: Auth endpoints only
- **Use Case**: Users who can authenticate but have no management access

## Public viewer and QR policy

The permission matrix below describes the unprefixed administrative API. A separate `/public` prefix intentionally exposes the minimized viewer schedule and QR-check-in surface without authentication. Those public endpoints are not role grants: they return active-row, minimized data only, never honor `include_deleted`, and do not expose administrative mutations. Public QR registration always records `registered_by` as `self`. The unprefixed registration detail and staff-registration endpoints are protected administrative paths.

## Permission Matrix

`public` in the authentication rows means the endpoint is intentionally unauthenticated and is not a role grant. `/auth/profile` is the only role-aware authentication row: it requires a valid token for any non-soft-deleted user.

| Resource/Endpoint                                                             | Method | superadmin | admin | viewer |
| ----------------------------------------------------------------------------- | ------ | ---------- | ----- | ------ |
| `/auth/login`                                                                 | POST   | public     | public | public   |
| `/auth/register`                                                              | POST   | disabled   | disabled | disabled |
| `/auth/logout`                                                                | POST   | public     | public | public   |
| `/auth/profile`                                                               | GET    | ✓          | ✓     | ✓      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}`               | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}/register`      | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-registrations`                           | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-registrations/{player_id}/register`      | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-registrations/summary`                   | GET    | ✓          | ✓     | ✗      |
| `/users`                                                                      | POST   | ✓          | ✗     | ✗      |
| `/users`                                                                      | GET    | ✓          | ✗     | ✗      |
| `/users/{id}`                                                                 | GET    | ✓          | ✗     | ✗      |
| `/users/{id}`                                                                 | PUT    | ✓          | ✗     | ✗      |
| `/users/{id}`                                                                 | DELETE | ✓          | ✗     | ✗      |
| `/users/{id}/restore`                                                         | POST   | ✓          | ✗     | ✗      |
| `/roles`                                                                      | GET    | ✓          | ✗     | ✗      |
| `/transaction-types`                                                          | GET    | ✓          | ✓     | ✗      |
| `/transaction-types/{id}`                                                     | GET    | ✓          | ✓     | ✗      |
| `/tournaments`                                                                | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{id}`                                                           | GET    | ✓          | ✓     | ✗      |
| `/tournaments`                                                                | POST   | ✓          | ✗     | ✗      |
| `/tournaments/{id}`                                                           | PUT    | ✓          | ✗     | ✗      |
| `/tournaments/{id}`                                                           | DELETE | ✓          | ✗     | ✗      |
| `/tournaments/{id}/restore`                                                   | POST   | ✓          | ✗     | ✗      |
| `/tournaments/{tournament_id}/communities`                                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/communities/{id}`                               | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/communities`                                    | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/communities/{id}`                               | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/communities/{id}`                               | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/communities/{id}/restore`                       | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts`                                         | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts/{id}`                                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts`                                         | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts/{id}`                                    | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts/{id}`                                    | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/courts/{id}/restore`                            | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups`                                         | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`                                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups`                                         | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`                                    | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/{id}`                                    | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/{id}/restore`                            | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players`                                        | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players/{id}`                                   | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players`                                        | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players/{id}`                                   | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players/{id}`                                   | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/players/{id}/restore`                           | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs`                                   | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs/{id}`                              | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs`                                   | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs/{id}`                              | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs/{id}`                              | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/player-pairs/{id}/restore`                      | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases`                                         | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases/{id}`                                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases`                                         | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases/{id}`                                    | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases/{id}`                                    | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/phases/{id}/restore`                            | POST   | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds`                                                   | GET    | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds/{id}`                                              | GET    | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds`                                                   | POST   | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds/{id}`                                              | PUT    | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds/{id}`                                              | DELETE | ✓          | ✓     | ✗      |
| `/phases/{phase_id}/rounds/{id}/restore`                                      | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches`                                        | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}`                                   | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches`                                        | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}`                                   | PATCH  | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/seed`                              | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/seed/a`                            | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/seed/b`                            | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/start`                             | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/complete`                          | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/walkover`                          | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/correct-score`                     | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/reset`                             | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/matches/{id}/clear-schedule`                    | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/brackets/generate`                              | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/{group_id}/standings`                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/groups/standings`                               | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/second-place-rankings`                          | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/second-place-rankings/generate`                 | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions`                                   | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions/{id}`                              | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions`                                   | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions/{id}`                              | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions/{id}`                              | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/transactions/{id}/restore`                      | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks`                                    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}`                               | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks`                                    | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}`                               | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}`                               | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}/restore`                       | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs`                                  | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs/{id}`                             | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs`                                  | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs/{id}`                             | PUT    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs/{id}`                             | DELETE | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/prize-configs/{id}/restore`                     | POST   | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/players/{player_id}/outstanding`        | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/players/{player_id}/receipts`           | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/players/{player_id}/summary`            | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/communities/{community_id}/outstanding` | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/communities/{community_id}/receipts`    | GET    | ✓          | ✓     | ✗      |
| `/tournaments/{tournament_id}/billing/communities/{community_id}/summary`     | GET    | ✓          | ✓     | ✗      |

## Implementation Details

### Database Schema

**roles table** (seed data):

```sql
INSERT INTO roles (id, name) VALUES
  (1, 'superadmin'),
  (2, 'admin'),
  (3, 'viewer');
```

**user_roles junction table**:

- Links users to roles (many-to-many relationship)
- Hard delete only (no soft delete)

**tournament_admins junction table**:

- Links admin users to specific tournaments for contextual access control
- Non-superadmin users can only manage tournaments they are assigned to
- Hard delete only (no soft delete)
- Composite primary key: (tournament_id, user_id)

### JWT Token Structure

The signed JWT includes the user identity and a snapshot of email/role claims:

```rust
pub struct Claims {
    pub sub: String,       // user UUID as string
    pub email: String,
    pub roles: Vec<String>, // login-time snapshot only
    pub exp: usize,        // Unix timestamp expiry
}
```

The embedded email and role claims are **not** trusted for authorization after issuance. Authentication middleware replaces them with current database state on every protected request.

### Authorization Middleware

The system uses two middleware layers:

1. **Authentication Middleware** (`auth_middleware`):
   - Validates JWT signature and expiry
   - Loads the current non-soft-deleted user and current role assignments from PostgreSQL
   - Replaces stale token email/role claims with that fresh state and stores it in request extensions
   - Returns 401 if the token is invalid, missing, malformed, or belongs to a missing/soft-deleted user

2. **Authorization Middleware** (`require_superadmin` or `require_admin_or_superadmin`):
   - Checks database-fresh role claims stored by authentication middleware
   - Applies explicit role membership checks (`superadmin` only or `admin`/`superadmin`)
   - Returns 403 if user lacks required permissions

### Route Protection

Routes are protected at different levels in `src/api/router.rs`:

```rust
// Public routes (no auth required)
.route("/auth/login", post(auth_handler::login))
.route("/auth/register", post(auth_handler::register))

// Authenticated routes (any authenticated user)
.route_layer(axum::middleware::from_fn_with_state(
    auth_service.clone(),
    auth_middleware,
))

// Role-specific routes (for example, superadmin-only user management)
.route_layer(axum::middleware::from_fn(require_superadmin))

// Tournament-scoped admin routes use:
.route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
```

## Authorization Logic

### Role Hierarchy

The system implements a role hierarchy where higher roles inherit lower role permissions:

- `superadmin` has all permissions (tournaments, users, roles)
- `admin` has auth endpoints + contextual tournament access (assigned tournaments only)
- `viewer` has auth endpoints only

### Contextual Tournament Access

The system implements resource-level permissions for tournament management through the `tournament_admins` junction table. This contextual access control applies to:

- **Tournament detail/list visibility** - Read access to assigned tournaments (create, update, delete, and restore remain superadmin-only)
- **Communities** - Full CRUD access
- **Courts** - Full CRUD access
- **Players** - Full CRUD access
- **Player Pairs** - Full CRUD access
- **Groups** - Full CRUD access
- **Phases and Rounds** - Full CRUD access
- **Matches and Bracket Generation** - Full mutation access
- **Transactions and Prize Ranks** - Scoped read and mutation access
- **Billing** - Scoped read access
- **Protected Player Registration Detail, Staff Registration, Summary, and Deletion** - Scoped admin access

**Implementation:**

A service-level `TournamentAccessPolicy` wraps the shared `check_tournament_access()` utility in `src/infrastructure/database/tournament_access.rs`. The utility accepts any SeaORM `ConnectionTrait`, so the same decision path can run on the primary connection or inside a database transaction.

1. **JWT Claims Extraction**: Handlers build a tournament actor from verified JWT claims.
2. **Fail Closed**: Missing or malformed user context is rejected before authorization.
3. **Superadmin Check**: Superadmins bypass tournament-assignment filtering explicitly.
4. **Admin Assignment Check**: Non-superadmins must have a `tournament_admins` row for the effective tournament.
5. **Path Binding**: For nested routes, the tournament in the URL must equal the tournament that owns the resource being read or mutated. Callers without access to the path tournament receive `403 Forbidden` before resource lookup. On direct nested resource routes, missing and cross-tournament resources both return `404 Not Found` so authorized callers cannot probe whether an out-of-scope UUID exists. Public nested detail routes and the `/public` QR player detail/registration paths use the same missing-versus-cross-tournament `404` behavior.
6. **Derived Tournaments**: Routes without a tournament ID derive the effective tournament from the parent resource, then apply the same policy.

The shared policy protects tournament detail, communities, courts, players, player pairs, groups, phases, rounds, matches, bracket generation, group standings, transactions, prize ranks, billing, and protected player-registration detail, staff registration, and deletion. Tournament-scoped IDs supplied in request bodies must belong to the same effective tournament; cross-tournament references are rejected before mutation.

### Permission Check Function

The authorization logic checks:

1. **For tournament endpoints**:
   - Superadmin: Full access to all tournaments
   - Admin: Contextual access to assigned tournaments only
   - Viewer: No access
2. **For user endpoints**: User must have `superadmin` role
3. **For roles endpoint**: User must have `superadmin` role
4. **For auth endpoints**: Any authenticated user can access
5. **For player-pairs endpoints**:
   - Superadmin: Full access to all player pairs
   - Admin: Contextual access to player pairs in assigned tournaments only
   - Delete operations: Superadmin or admin with tournament access (enforced at the service layer)
   - Viewer: No access

### Error Responses

- **401 Unauthorized**: Missing or invalid JWT token
- **403 Forbidden**: Valid token but insufficient permissions

## Testing

### Test Users

The old migration-seeded `superadmin@test.com`, `admin@test.com`, and `viewer@test.com` accounts are no longer present after migrations. They used known passwords and must not be recreated. For local testing, bootstrap a superadmin explicitly with the `seed_superadmin` command and operator-chosen credentials, then create additional admin or viewer users through the superadmin-only user endpoints.

### Testing Permissions

Use locally created users to verify permission boundaries. The scripts and examples do not carry default credentials; supply the account you bootstrapped or created through environment variables:

```bash
export TEST_LOGIN_EMAIL='admin@example.com'
export TEST_LOGIN_PASSWORD='use-the-operator-chosen-password'

LOGIN_PAYLOAD=$(jq -n \
  --arg email "$TEST_LOGIN_EMAIL" \
  --arg password "$TEST_LOGIN_PASSWORD" \
  '{email: $email, password: $password}')
TOKEN=$(curl -s -X POST http://localhost:3000/auth/login \
  -H "Content-Type: application/json" \
  -d "$LOGIN_PAYLOAD" | jq -r '.data.token')

curl -s http://localhost:3000/tournaments \
  -H "Authorization: Bearer $TOKEN" | jq
```

Repeat the login step with locally created admin and viewer accounts to verify their respective permission boundaries.

## Security Considerations

1. **Token Validation**: All protected routes validate JWT signature and expiry before processing
2. **Fresh Authorization State**: Current user existence, soft-deletion state, and roles are loaded on every protected request; deletion, demotion, and promotion take effect immediately
3. **Role Assignment**: Role assignment should be restricted to superadmin users only
4. **Token Expiry**: JWT tokens expire after 24 hours
5. **Logout Tradeoff**: Logout is semantic and client-side only; it does not revoke a copied token before expiry. This is the accepted DG-12 tradeoff for the current stateless JWT design.
6. **Password Policy**: Newly set passwords must contain at least 12 characters and must not be whitespace-only
7. **Password Hashing**: Passwords are hashed using bcrypt, with hash/verification work offloaded from Tokio async worker threads
8. **Login Enumeration Contract**: Unknown emails and wrong passwords return the same generic invalid-credentials response; unknown emails still incur dummy bcrypt verification work
9. **HTTPS**: Production deployments should use HTTPS to protect tokens in transit

## Postman Collection Testing with RBAC

The Postman collection generator scripts in `scripts/` need to be updated to test the RBAC system:

### Current Scripts

- `gen_postman_auth.py` - Tests auth endpoints (login, register, profile, logout)
- `gen_postman_users.py` - Tests user CRUD operations
- `gen_postman_tournaments.py` - Tests tournament CRUD operations
- `gen_postman_roles.py` - Tests role listing

### RBAC Testing Strategy

To properly test the RBAC system with Postman:

1. **Create separate Postman environments** for each role:
   - `superadmin-env` - Uses locally created superadmin credentials
   - `admin-env` - Uses locally created admin credentials
   - `viewer-env` - Uses locally created viewer credentials

2. **Update test scripts** to use role-specific credentials:
   - Scripts read `TEST_LOGIN_EMAIL` and `TEST_LOGIN_PASSWORD`; never commit or hard-code those values
   - Scripts that exercise disabled registration or superadmin user creation read `TEST_REGISTER_EMAIL`, `TEST_REGISTER_PASSWORD`, or `TEST_CREATED_USER_PASSWORD` where applicable
   - Auth/user generators replace credential fields with empty Postman variables and redact captured bearer-token examples; still review generated collections before committing them
   - Run each script multiple times with different credentials to verify permissions

3. **Expected test results by role**:

   **superadmin**:
   - All auth endpoints: ✓
   - All user endpoints: ✓
   - All tournament endpoints: ✓

   **admin**:
   - All auth endpoints: ✓
   - User endpoints: ✗ (403 Forbidden)
   - Tournament list/detail and scoped tournament-resource endpoints: ✓ only for assigned tournaments
   - Tournament create/update/delete/restore: ✗ (403 Forbidden)
   - Roles endpoint: ✗ (403 Forbidden)

   **viewer**:
   - All auth endpoints: ✓
   - User endpoints: ✗ (403 Forbidden)
   - Tournament endpoints: ✗ (403 Forbidden)
   - Roles endpoint: ✗ (403 Forbidden)

### Example: Testing Tournament Access

```bash
# Test with superadmin (should succeed)
BASE_URL=http://localhost:3000 TEST_LOGIN_EMAIL="$SUPERADMIN_EMAIL" TEST_LOGIN_PASSWORD="$SUPERADMIN_PASSWORD" python3 scripts/gen_postman_tournaments.py

# Test with admin (tournament create/update/delete/restore should fail with 403;
# assigned tournament read and scoped resource access should succeed)
BASE_URL=http://localhost:3000 TEST_LOGIN_EMAIL="$ADMIN_EMAIL" TEST_LOGIN_PASSWORD="$ADMIN_PASSWORD" python3 scripts/gen_postman_tournaments.py
```

### Updating Postman Scripts

To update the scripts for RBAC testing:

1. Add role selection as an environment variable:

   ```python
   ROLE = os.environ.get("TEST_ROLE", "viewer")  # default to viewer for safety
   ```

2. Map roles to credentials:

   ```python
   LOGIN_PAYLOAD = {
       "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
       "password": os.environ.get("TEST_LOGIN_PASSWORD", ""),
   }
   ```

3. Update collection metadata to include role information:
   ```python
   collection["info"]["description"] = f"Auto-generated for role: {ROLE}\nGenerated: {datetime.utcnow().isoformat()}Z"
   ```

## Future Enhancements

Potential improvements to the RBAC system:

1. **Fine-grained permissions**: Replace role-based with permission-based access control
2. **Resource-level permission granularity**: Refine the existing tournament-scoped access model beyond broad admin assignment where a concrete operational need emerges
3. **Role expiration**: Add time-based role assignments
4. **Audit logging**: Track all permission checks and denials
5. **Token refresh**: Implement refresh token mechanism
6. **Postman RBAC testing**: Update Postman scripts to automatically test all role permutations
