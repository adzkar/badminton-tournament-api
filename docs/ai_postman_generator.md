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
- Use a disposable database and operator-chosen local credentials. The scripts perform mutating smoke tests and must not be run against production or data you need to keep.
- Provide either `TEST_AUTH_TOKEN` or the `TEST_LOGIN_EMAIL`/`TEST_LOGIN_PASSWORD` pair. Supplying login credentials also lets the auth generator capture a truthful live login success example; token-only regeneration intentionally omits that one example rather than fabricating it. `TEST_CREATED_USER_PASSWORD` is an optional override for the disposable user-management fixture password; when omitted, that generator uses a random per-run password. Secrets stay in the environment and must never be written into the collection. Fixture setup must be able to create tournaments, so the account or token needs the `superadmin` role for a full canonical regeneration.

## API contract requirements

- Follow [ADR-0005](adr/0005-preserve-http-200-success-compatibility.md): successful create, update, delete, restore, generation, and lifecycle-action examples are HTTP 200 in the unversioned API. Do not label examples as `201 Created` or `204 No Content`.
- Public self-registration is disabled. Do not use `POST /auth/register` to bootstrap smoke-test users; supply existing local credentials through `TEST_LOGIN_EMAIL` and `TEST_LOGIN_PASSWORD` instead.
- Unprefixed tournament-resource endpoints are protected administrative routes. Only routes explicitly under `/public` — plus `/`, login, disabled register, logout, and health endpoints — are unauthenticated. Keep `auth_required` labels and Authorization headers consistent with [the endpoint policy matrix](endpoint_policy_matrix.md).
- Error examples use the current wire shape `{"message": "...", "error": {}}`.
- Never commit real bearer tokens, passwords, operator credentials, operator names/emails, or the authenticated operator's user identifier in captured examples. Redact tokens and operator identity values, and use collection variables for credential fields.
- `postman/api_collection.json` is tracked API documentation. Regenerate it deliberately against a disposable environment and review the diff before committing.

## Regenerating the canonical tracked collection

Use the orchestrated runner when updating the tracked collection for a commit:

```bash
BASE_URL=http://localhost:3000 \
TEST_LOGIN_EMAIL=<local-test-email> \
TEST_LOGIN_PASSWORD=<local-test-password> \
TEST_CREATED_USER_PASSWORD=<disposable-created-user-password> \
python3 scripts/regenerate_postman_collection.py
```

The runner resets `postman/api_collection.json` to a minimal skeleton, authenticates once for protected fixture setup, runs every real generator in a stable order, and then runs `scripts/validate_postman_collection.py`. It intentionally excludes the `gen_postman_<resource_name>.py` template. If generation or validation fails, it restores the pre-run collection rather than leaving a partial tracked file. `BASE_URL` selects the disposable API used for live captures, while the committed `{{base_url}}` collection variable defaults to the canonical local URL `http://localhost:3000`; override that stored value only deliberately with `POSTMAN_COLLECTION_BASE_URL`. Most resource generators create their own disposable tournaments and rows through `scripts/postman_smoke_fixture.py`; they do not mutate arbitrary pre-existing tournament data. Fixture rows are generally left behind in the disposable database rather than deleted, because deleting tournament structures is not a supported cascade-safe cleanup operation.

The validator is offline, runs in CI, and can also be run independently:

```bash
python3 scripts/validate_postman_collection.py
```

It compares collection requests and router-mounted pairs with every canonical method/path pair in [the endpoint policy matrix](endpoint_policy_matrix.md), including the intentionally unauthenticated pairs, and checks stale routes, missing routes, path-variable names, Authorization headers in primary and saved original requests, collection variables, 201/204 drift, error-example envelopes, forbidden administrative keys in minimized public success examples, unredacted operator `created_by` identifiers, duplicate exact requests, and common bearer-token leakage. The `public` folder is the single complete public-surface folder. In particular, the public QR detail/registration requests intentionally live only there; the `player_registrations` folder contains the protected staff workflow without duplicating those public requests.

Individual generators still support append/update mode for focused development, but the canonical committed collection should come from the runner so stale folders and examples cannot accumulate.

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
- **Auth responses**: `{"message": "Login successful", "data": {"token": "...", "user": {}}}`

If your API uses a different structure, you'll need to modify the `build_id_extraction_script()` function in the generator script.
