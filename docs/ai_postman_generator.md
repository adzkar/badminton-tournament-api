# Dynamic API Postman Collection Generator

This directory contains a utility for generating a **single Postman Collection v2.1 JSON** file for all REST APIs.

Instead of hardcoding examples or manually constructing collections in the Postman UI, this script performs a live **Smoke Test** against your running API. It authenticates, hits the endpoints with success and failure payloads, captures the _actual_ JSON responses, and appends them to a single Postman collection organized by folders.

## Key Features

- **Single Collection**: All resources are added to one `api_collection.json` file
- **Folder Organization**: Each resource gets its own folder following URL patterns
- **Append Mode**: Scripts add/update folders without overwriting existing ones
- **Live Testing**: Captures real API responses during smoke tests
- **Automatic Variable Extraction**: Automatically extracts and sets environment variables from API responses
  - `token`: Extracted from login response (auth endpoints)
  - `{entity}_id`: Extracted from list endpoints (first item) or create responses

## Prerequisites

- **Python 3.x** (Uses built-in `json`, `os`, and `urllib` — no `pip install` required).
- The API must be running locally (e.g., `http://localhost:3000`).

## How to Use

### 1. Create the Script

Duplicate the template script and name it `scripts/gen_postman_<resource_name>.py` (e.g., `gen_postman_users.py`).

### 2. Configure the Live Test

Open the script and configure the **"Configuration & Payloads"** section.

- Set `FOLDER_NAME` to match your resource (e.g., "users", "auth", "root")
- Set up the `LOGIN_PAYLOAD` so the script can get a Bearer token (if needed)
- Provide the `CREATE_BODY_SUCCESS` and `CREATE_BODY_BAD_REQUEST` payloads
- For list endpoints, add **ALL** query parameters using `query_params` in `build_pm_request`
  - Verify parameter names match your API's actual query params (e.g., `page_size` not `limit`)
  - Include pagination params: `page`, `page_size`
  - Include filtering params: `search`, `filter`, `include_deleted`, etc.
  - Add multiple example requests with different parameter combinations to demonstrate usage

**Important: Postman Variable Formatting**

- When building Postman request paths with variables, use double braces in Python f-strings to produce Postman's double-brace syntax
- Example: `f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}"` produces `/tournaments/{{tournament_id}}/communities` in the Postman collection
- For entity IDs: `f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}"` produces `/communities/{{community_id}}`
- This is required because Python f-strings use `{{` to escape a single `{` in the output

**Folder Naming Convention**:

- Use `"root"` for endpoints at `/` (no folder nesting)
- Use resource name for endpoints like `/auth`, `/users`, etc.

**Note**: For non-CRUD endpoints (e.g., auth endpoints), you may need to customize the smoke test section to match your specific API structure. The template assumes standard CRUD operations; adapt the test calls and Postman collection builder accordingly.

### 3. Run the Generator

Execute the script from your terminal:

```bash
# Default (hits localhost:3000)
python3 scripts/gen_postman_users.py

# Or test against staging:
BASE_URL=https://api.staging.mysite.com python3 scripts/gen_postman_users.py
```

The script will:

1. Run smoke tests against your API
2. Load the existing `postman/api_collection.json` (or create a new one)
3. Find or create the folder specified by `FOLDER_NAME`
4. Add/update the folder with the new endpoints and responses
5. Save the updated collection

### 4. Import to Postman

Import `postman/api_collection.json` into Postman to see all your API endpoints organized by folders.

## Automatic Environment Variable Extraction

The Postman collection includes test scripts that automatically extract and set environment variables from API responses. This eliminates the need to manually copy-paste IDs between requests.

### How It Works

1. **Token Extraction** (Auth endpoints)
   - When you run the Login request, the test script automatically extracts the `token` from the response
   - The token is stored in the collection variable `{{token}}`
   - All subsequent authenticated requests use this variable automatically

2. **Entity ID Extraction** (CRUD endpoints)
   - **List endpoints**: When you run a list request (e.g., `GET /users`), the script extracts the ID from the first item in the response (`data.items[0].id`) and sets `{{user_id}}`
   - **Create endpoints**: When you run a create request (e.g., `POST /tournaments`), the script extracts the ID from the created resource (`data.id`) and sets `{{tournament_id}}`
   - These IDs are then used in subsequent requests like `GET /users/{{user_id}}`, `PUT /tournaments/{{tournament_id}}`, etc.

### Variable Naming Convention

- `token`: Authentication token (set by auth endpoints)
- `{entity}_id`: Entity-specific ID (e.g., `user_id`, `tournament_id`, `role_id`)

### Response Structure Requirements

The automatic extraction assumes your API follows this response structure:

- **List responses**: `{"data": {"items": [{"id": "...", ...}], ...}}`
- **Single item responses**: `{"data": {"id": "...", ...}}`
- **Auth responses**: `{"data": {"token": "...}}` or `{"token": "..."}`

If your API uses a different structure, you'll need to modify the `build_id_extraction_script()` function in the generator script.
