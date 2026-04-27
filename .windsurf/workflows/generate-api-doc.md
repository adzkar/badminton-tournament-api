---
description: Generate Postman collection for a specific resource
---

This workflow generates a Postman collection for a specific API resource by creating a generator script, configuring it, running it against the live API, and committing changes following conventional commits.

## Prerequisites

- Python 3.x installed
- API running locally (e.g., http://localhost:3000) or staging URL available
- Git repository initialized with proper .gitignore

## Steps

### 0. Create Feature Branch

Create a new feature branch for this work. The branch name will be automatically generated based on the resource name.

```bash
git checkout -b chore/update-[RESOURCE]-postman
```

For example, if generating docs for "users", the branch would be `chore/update-users-postman`.

**No commit** - this is just branch creation.

### 1. Create the generator script

Duplicate the template script and name it for your resource:

```bash
# The template is at scripts/gen_postman_<resource_name>.py
# Copy it and rename for your specific resource
cp scripts/gen_postman_<resource_name>.py scripts/gen_postman_[RESOURCE].py
```

Replace `[RESOURCE]` with your resource name (e.g., `users`, `auth`, `matches`).

**Git commit after this step:**

```bash
git add scripts/gen_postman_[RESOURCE].py
git commit -m "feat(scripts): add postman generator for [RESOURCE]"
```

### 2. Configure the live test

Open the script `scripts/gen_postman_[RESOURCE].py` and configure the "Configuration & Payloads" section:

- Set `FOLDER_NAME` to match your resource (e.g., "users", "auth", "root")
  - Use `"root"` for endpoints at `/` (no folder nesting)
  - Use resource name for endpoints like `/auth`, `/users`, etc.
- Set up `LOGIN_PAYLOAD` so the script can get a Bearer token (if needed)
- Provide `CREATE_BODY_SUCCESS` and `CREATE_BODY_BAD_REQUEST` payloads
- For list endpoints, add **ALL** query parameters using `query_params` in `build_pm_request`
  - Verify parameter names match your API's actual query params (e.g., `page_size` not `limit`)
  - Include pagination params: `page`, `page_size`
  - Include filtering params: `search`, `filter`, `include_deleted`, etc.
  - Add multiple example requests with different parameter combinations to demonstrate usage

**Note**: For non-CRUD endpoints (e.g., auth endpoints), you may need to customize the smoke test section to match your specific API structure. The template assumes standard CRUD operations; adapt the test calls and Postman collection builder accordingly.

**Git commit after this step:**

```bash
git add scripts/gen_postman_[RESOURCE].py
git commit -m "feat(scripts): configure postman generator for [RESOURCE]"
```

### 3. Run the generator

Execute the script from your terminal:

```bash
# Default (hits localhost:3000)
python3 scripts/gen_postman_[RESOURCE].py

# Or test against staging:
BASE_URL=https://api.staging.mysite.com python3 scripts/gen_postman_[RESOURCE].py
```

The script will:

1. Run smoke tests against your API
2. Load the existing `postman/api_collection.json` (or create a new one)
3. Find or create the folder specified by `FOLDER_NAME`
4. Add/update the folder with the new endpoints and responses
5. Save the updated collection

**Git commit after this step:**

```bash
git add postman/api_collection.json
git commit -m "docs(postman): update api collection with [RESOURCE] endpoints"
```

### 4. Verify the collection

Import `postman/api_collection.json` into Postman to see all your API endpoints organized by folders. Verify:

- All endpoints for the resource are in the correct folder
- Success and failure response examples are captured
- The collection structure matches your API

**No git commit** - this is a verification step.

### 5. Merge to Master

After verification is complete, merge the feature branch back to master.

1. **Pull latest changes from master:**

   ```bash
   git checkout master
   git pull origin master
   ```

2. **Merge the feature branch:**

   ```bash
   git merge chore/update-[RESOURCE]-postman
   ```

3. **Resolve conflicts if any occur:**

   Check for conflicts:

   ```bash
   git status
   ```

   **For code files (scripts/):**
   - Open each conflicted file and review the changes
   - Keep feature branch changes for the new generator script being added
   - Keep master changes if they're unrelated bug fixes or improvements
   - If both branches have valid changes to the same section, manually merge both sets of changes
   - Mark conflicts as resolved: `git add <file>`

   **For `postman/api_collection.json`:**
   - Accept the conflicts during merge
   - After resolving conflicts, re-run all postman generator scripts to regenerate the complete collection:

     ```bash
     # List all postman generator scripts
     ls scripts/gen_postman_*.py

     # Run each generator script (example)
     BASE_URL=http://localhost:3000 python3 scripts/gen_postman_users.py
     BASE_URL=http://localhost:3000 python3 scripts/gen_postman_tournaments.py
     # ... run for all resources
     ```

   - This ensures all resources from both branches are included in the collection
   - Stage the regenerated collection: `git add postman/api_collection.json`

4. **Complete the merge:**

   ```bash
   git commit  # Only needed if there were conflicts
   ```

5. **Push to master:**

   ```bash
   git push origin master
   ```

6. **Delete the feature branch:**
   ```bash
   git branch -d chore/update-[RESOURCE]-postman
   ```

## Git Commit Rules

Follow these rules from `docs/ai_git_guide.md`:

- **One commit per step** - each successful step gets its own commit
- **Conventional commits format**: `<type>(<scope>): <description>`
- **Types**:
  - `feat` for new files/features (scripts, configurations)
  - `docs` for documentation changes (postman collection)
- **Scopes**:
  - `(scripts)` for generator scripts
  - `(postman)` for collection updates
- **Description**: lowercase, imperative, no period (e.g., "add postman generator for users")
- **Never commit**: `.env`, build artifacts, or generated entities
- **Stage specific files only** - never use `git add .`

## Example Usage

To generate postman docs for a "users" resource:

```bash
# 1. Create script
cp scripts/gen_postman_<resource_name>.py scripts/gen_postman_users.py
git add scripts/gen_postman_users.py
git commit -m "feat(scripts): add postman generator for users"

# 2. Configure script (edit the file manually)
# - Set FOLDER_NAME = "users"
# - Configure LOGIN_PAYLOAD, CREATE_BODY_SUCCESS, CREATE_BODY_BAD_REQUEST
git add scripts/gen_postman_users.py
git commit -m "feat(scripts): configure postman generator for users"

# 3. Run generator
python3 scripts/gen_postman_users.py
git add postman/api_collection.json
git commit -m "docs(postman): update api collection with users endpoints"

# 4. Verify in Postman (manual step)
```
