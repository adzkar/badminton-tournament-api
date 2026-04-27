---
description: Update API documentation by parsing router configuration and comparing with existing docs
---

# Workflow: Update API Documentation

This workflow updates `docs/api_endpoints.md` and `docs/rbac_system.md` by parsing the actual router configuration in `src/api/router.rs`, comparing it with existing documentation, and applying updates.

## Step 1 — Parse Router Configuration

Parse `src/api/router.rs` to extract all route information.

**Extract for each route function (e.g., `auth_routes`, `user_routes`, `tournament_routes`, `community_routes`):**
- Route path (e.g., `/auth/login`, `/users`, `/tournaments/{id}`)
- HTTP method (GET, POST, PUT, DELETE)
- Middleware applied:
  - `auth_middleware` → requires authentication
  - `require_superadmin` → superadmin only
  - `require_admin_or_superadmin` → admin and superadmin
  - No middleware → public endpoint

**Group routes by resource:**
- Authentication: `/auth/*` endpoints
- Users: `/users/*` endpoints
- Roles: `/roles/*` endpoints
- Tournaments: `/tournaments/*` endpoints
- Communities: `/communities/*` endpoints
- Health Check: `/` root endpoint

## Step 2 — Parse Existing Documentation

Read the current state of both documentation files.

**From `docs/api_endpoints.md`:**
- Extract all existing endpoint entries
- Note the structure and format used
- Identify which resources are documented

**From `docs/rbac_system.md`:**
- Extract the permission matrix table
- Note the format for marking access levels (✓, ✗, ✓*)
- Identify which endpoints are in the matrix

## Step 3 — Compare and Identify Discrepancies

Compare the parsed router configuration against the existing documentation.

**Check for:**
1. **Missing endpoints** in documentation (exist in router but not in docs)
2. **Orphaned endpoints** in documentation (exist in docs but not in router)
3. **Incorrect RBAC markings** (middleware differs from documented access)
4. **Incorrect HTTP methods** (method in router differs from docs)
5. **Missing resources** (entire resource section missing)

**Generate a discrepancy report:**
- List each discrepancy with details
- Categorize as: missing, orphaned, incorrect RBAC, incorrect method
- Provide the router configuration vs documentation comparison

## Step 4 — Determine Update Mode

Ask the user which update mode to use.

**Options:**
- **Full regeneration** - Replace entire documentation from router configuration
- **Selective update** - Update only specific resources (e.g., "update tournaments only")
- **Append only** - Add missing endpoints without removing orphaned ones
- **Report only** - Show discrepancies without making changes

If selective update is chosen, ask which resources to update (e.g., "tournaments", "communities").

## Step 5 — Update `docs/api_endpoints.md`

Based on the chosen update mode, update the API endpoints documentation.

**For each resource section:**
- Maintain the existing section structure
- Update endpoint list to match router configuration
- Format: `- `METHOD` PATH` - Description (access level)`
- Access levels:
  - `(public)` - no authentication required
  - `(authenticated)` - requires valid JWT token
  - `(authenticated, superadmin only)` - requires superadmin role
  - `(authenticated, admin and superadmin)` - requires admin or superadmin role

**If full regeneration:**
- Rebuild entire file from router configuration
- Maintain the same section order as router functions

**If selective update:**
- Only update the specified resource sections
- Leave other sections unchanged

**If append only:**
- Add missing endpoints to existing sections
- Do not remove any existing entries

## Step 6 — Update `docs/rbac_system.md`

Update the permission matrix table in the RBAC documentation.

**For each endpoint in the matrix:**
- Update access markings based on middleware:
  - `auth_middleware` only → ✓ for all roles (superadmin, admin, viewer)
  - `require_superadmin` → ✓ for superadmin, ✗ for admin/viewer
  - `require_admin_or_superadmin` → ✓ for superadmin/admin, ✗ for viewer
  - No middleware → ✓ for all roles (public)
- Add contextual access notes (e.g., ✓* for tournament admin contextual access)

**For new endpoints:**
- Add rows to the matrix table
- Include all three role columns (superadmin, admin, viewer)
- Mark access levels appropriately

**If full regeneration:**
- Rebuild entire permission matrix from router configuration
- Maintain the table structure and format

**If selective update:**
- Only update rows for specified resources
- Leave other rows unchanged

**If append only:**
- Add missing endpoint rows
- Do not remove existing rows

## Step 7 — Verify Updates

After updating the documentation:

1. **Read both updated files** to confirm changes
2. **Cross-reference with router configuration** to ensure accuracy
3. **Check formatting consistency** with existing documentation style
4. **Verify no duplicate entries** exist

## Step 8 — Commit Changes

If changes were made (not report-only mode):

```bash
git add docs/api_endpoints.md docs/rbac_system.md
git commit -m "docs: update API documentation to match router configuration"
```

If selective update, specify the resources in the commit message:
```bash
git commit -m "docs: update tournaments and communities API documentation"
```

## Step 9 — Report Summary

Provide a summary to the user:

- **Update mode used** (full, selective, append, report-only)
- **Resources updated** (if selective)
- **Endpoints added** (count and list)
- **Endpoints removed** (count and list, if applicable)
- **RBAC corrections made** (count and description)
- **Discrepancies found** (if report-only mode)
- **Files modified** (api_endpoints.md, rbac_system.md, or none)

## Example Usage Scenarios

**Scenario 1: After adding a new resource**
- User: "Update docs for the new communities resource"
- Workflow: Parse router, identify new community endpoints, append to docs, commit

**Scenario 2: RBAC middleware changes**
- User: "Update docs - we changed tournaments to use require_admin_or_superadmin"
- Workflow: Parse router, identify RBAC changes, update matrix, commit

**Scenario 3: Full documentation audit**
- User: "Compare docs against router and report discrepancies"
- Workflow: Parse both, generate discrepancy report, no changes

**Scenario 4: Selective update**
- User: "Update only the tournaments section in the docs"
- Workflow: Parse router, update tournaments section only, leave others unchanged, commit

## Constraints

- Never modify router.rs - only read from it
- Never remove the "Health Check" section from api_endpoints.md
- Never change the table structure in rbac_system.md permission matrix
- Always maintain the existing markdown formatting and style
- Always preserve the contextual access notes (e.g., ✓* explanations)
- Never commit without user confirmation in report-only mode
