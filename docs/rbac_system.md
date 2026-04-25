# Role-Based Access Control (RBAC) System

## Overview

The Badminton Tournament API implements a three-tier role-based permission system to control access to different endpoints based on user roles.

## Roles

The system defines three roles with increasing levels of access:

### 1. superadmin

- **ID**: 1
- **Access**: Full access to all endpoints including tournament management
- **Use Case**: System administrators who need complete control over the system

### 2. admin

- **ID**: 2
- **Access**: All endpoints except tournament management
- **Use Case**: Administrative users who manage users and roles but not tournaments

### 3. viewer

- **ID**: 3
- **Access**: Read-only access (GET requests) to non-tournament endpoints
- **Use Case**: Users who need to view data but not modify it

## Permission Matrix

| Resource/Endpoint          | Method | superadmin | admin | viewer |
| -------------------------- | ------ | ---------- | ----- | ------ |
| `/auth/login`              | POST   | ✓          | ✓     | ✓      |
| `/auth/register`           | POST   | ✓          | ✓     | ✓      |
| `/auth/logout`             | POST   | ✓          | ✓     | ✓      |
| `/auth/profile`            | GET    | ✓          | ✓     | ✓      |
| `/users`                   | GET    | ✓          | ✓     | ✓      |
| `/users/:id`               | GET    | ✓          | ✓     | ✓      |
| `/users/:id`               | PUT    | ✓          | ✓     | ✗      |
| `/users/:id`               | DELETE | ✓          | ✓     | ✗      |
| `/users/:id/restore`       | POST   | ✓          | ✓     | ✗      |
| `/roles`                   | GET    | ✓          | ✓     | ✓      |
| `/tournaments`             | GET    | ✓          | ✗     | ✗      |
| `/tournaments/:id`         | GET    | ✓          | ✗     | ✗      |
| `/tournaments`             | POST   | ✓          | ✗     | ✗      |
| `/tournaments/:id`         | PUT    | ✓          | ✗     | ✗      |
| `/tournaments/:id`         | DELETE | ✓          | ✗     | ✗      |
| `/tournaments/:id/restore` | POST   | ✓          | ✗     | ✗      |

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

### JWT Token Structure

The JWT token includes user roles in the claims:

```rust
pub struct Claims {
    pub sub: String,       // user UUID as string
    pub email: String,
    pub roles: Vec<String>, // e.g., ["admin", "viewer"]
    pub exp: usize,        // Unix timestamp expiry
}
```

### Authorization Middleware

The system uses two middleware layers:

1. **Authentication Middleware** (`auth_middleware`):
   - Validates JWT token
   - Extracts claims and stores in request extensions
   - Returns 401 if token is invalid or missing

2. **Authorization Middleware** (`require_role`):
   - Checks if user has required role
   - Supports role hierarchy (superadmin > admin > viewer)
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

// Role-specific routes (e.g., superadmin only for tournaments)
.route_layer(axum::middleware::from_fn_with_state(
    auth_service.clone(),
    require_role("superadmin"),
))
```

## Authorization Logic

### Role Hierarchy

The system implements a role hierarchy where higher roles inherit lower role permissions:

- `superadmin` has all permissions
- `admin` has viewer permissions plus user management
- `viewer` has read-only access

### Permission Check Function

The authorization logic checks:

1. **For tournament endpoints**: User must have `superadmin` role
2. **For user mutation endpoints (PUT/DELETE)**: User must have `admin` or `superadmin` role
3. **For read-only endpoints**: Any authenticated user can access

### Error Responses

- **401 Unauthorized**: Missing or invalid JWT token
- **403 Forbidden**: Valid token but insufficient permissions

## Testing

### Test Users

The system includes three test users for testing different permission levels:

1. **superadmin@test.com** (password: superadmin123)
   - Role: superadmin
   - Can access all endpoints

2. **admin@test.com** (password: admin123)
   - Role: admin
   - Can access all except tournaments

3. **viewer@test.com** (password: viewer123)
   - Role: viewer
   - Can only access GET endpoints (non-tournament)

### Testing Permissions

Use the test users to verify permission boundaries:

```bash
# Test superadmin access to tournaments
TOKEN=$(curl -s -X POST http://localhost:3000/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email":"superadmin@test.com","password":"Superadmin123"}' | jq -r '.data.token')

curl -s http://localhost:3000/tournaments \
  -H "Authorization: Bearer $TOKEN" | jq

# Test admin access to tournaments (should fail with 403)
TOKEN=$(curl -s -X POST http://localhost:3000/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email":"admin@test.com","password":"Admin123"}' | jq -r '.data.token')

curl -s http://localhost:3000/tournaments \
  -H "Authorization: Bearer $TOKEN" | jq
```

## Security Considerations

1. **Token Validation**: All protected routes validate JWT tokens before processing
2. **Role Assignment**: Role assignment should be restricted to superadmin users only
3. **Token Expiry**: JWT tokens expire after 24 hours
4. **Password Hashing**: All passwords are hashed using bcrypt
5. **HTTPS**: Production deployments should use HTTPS to protect tokens in transit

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
   - `superadmin-env` - Uses superadmin@test.com credentials
   - `admin-env` - Uses admin@test.com credentials
   - `viewer-env` - Uses viewer@test.com credentials

2. **Update test scripts** to use role-specific credentials:
   - Modify `LOGIN_PAYLOAD` in each script to use the appropriate test user
   - Run each script multiple times with different credentials to verify permissions

3. **Expected test results by role**:

   **superadmin@test.com**:
   - All auth endpoints: ✓
   - All user endpoints: ✓
   - All tournament endpoints: ✓

   **admin@test.com**:
   - All auth endpoints: ✓
   - All user endpoints: ✓
   - Tournament endpoints: ✗ (403 Forbidden)

   **viewer@test.com**:
   - All auth endpoints: ✓
   - User GET endpoints: ✓
   - User PUT/DELETE/restore: ✗ (403 Forbidden)
   - Tournament endpoints: ✗ (403 Forbidden)

### Example: Testing Tournament Access

```bash
# Test with superadmin (should succeed)
BASE_URL=http://localhost:3000 LOGIN_PAYLOAD='{"email":"superadmin@test.com","password":"superadmin123"}' python3 scripts/gen_postman_tournaments.py

# Test with admin (should fail with 403 on tournament endpoints)
BASE_URL=http://localhost:3000 LOGIN_PAYLOAD='{"email":"admin@test.com","password":"admin123"}' python3 scripts/gen_postman_tournaments.py
```

### Updating Postman Scripts

To update the scripts for RBAC testing:

1. Add role selection as an environment variable:

   ```python
   ROLE = os.environ.get("TEST_ROLE", "viewer")  # default to viewer for safety
   ```

2. Map roles to credentials:

   ```python
   ROLE_CREDENTIALS = {
       "superadmin": {"email": "superadmin@test.com", "password": "superadmin123"},
       "admin": {"email": "admin@test.com", "password": "admin123"},
       "viewer": {"email": "viewer@test.com", "password": "viewer123"},
   }
   LOGIN_PAYLOAD = ROLE_CREDENTIALS[ROLE]
   ```

3. Update collection metadata to include role information:
   ```python
   collection["info"]["description"] = f"Auto-generated for role: {ROLE}\nGenerated: {datetime.utcnow().isoformat()}Z"
   ```

## Future Enhancements

Potential improvements to the RBAC system:

1. **Fine-grained permissions**: Replace role-based with permission-based access control
2. **Resource-level permissions**: Allow users to access only their own resources
3. **Role expiration**: Add time-based role assignments
4. **Audit logging**: Track all permission checks and denials
5. **Token refresh**: Implement refresh token mechanism
6. **Postman RBAC testing**: Update Postman scripts to automatically test all role permutations
