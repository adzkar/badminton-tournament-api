# Dynamic API Postman Collection Generator

This directory contains a utility for generating **Postman Collection v2.1 JSON** files for our REST APIs.

Instead of hardcoding examples or manually constructing collections in the Postman UI, this script performs a live **Smoke Test** against your running API. It authenticates, hits the endpoints with success and failure payloads, captures the _actual_ JSON responses, and packages them into a ready-to-import Postman collection.

## Prerequisites

- **Python 3.x** (Uses built-in `json`, `os`, and `urllib` — no `pip install` required).
- The API must be running locally (e.g., `http://localhost:3000`).

## How to Use

### 1. Create the Script

Duplicate the template script below and name it `scripts/gen_postman_<resource_name>.py` (e.g., `gen_postman_users.py`).

### 2. Configure the Live Test

Open the script and configure the **"Configuration & Payloads"** section.

- Set up the `LOGIN_PAYLOAD` so the script can get a Bearer token.
- Provide the `CREATE_BODY_SUCCESS` and `CREATE_BODY_BAD_REQUEST` payloads.

**Note**: For non-CRUD endpoints (e.g., auth endpoints), you may need to customize the smoke test section to match your specific API structure. The template assumes standard CRUD operations; adapt the test calls and Postman collection builder accordingly.

### 3. Run the Generator

Execute the script from your terminal:

```bash
# Default (hits localhost:3000)
python3 scripts/gen_postman_users.py

# Or test against staging:
BASE_URL=[https://api.staging.mysite.com](https://api.staging.mysite.com) python3 scripts/gen_postman_users.py
```
