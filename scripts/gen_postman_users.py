#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator.
Performs a live smoke test against the API to capture real responses,
then appends to a single Postman v2.1 compatible JSON collection with folder structure.
"""

import os
import json
import urllib.request
import urllib.error

from postman_smoke_fixture import fetch_operator_user_id, redact_operator_identity

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "user"
ENTITY_PLURAL = "users"

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = ENTITY_PLURAL  # e.g., "users", "auth", "root"

# Auth Configuration
# Public self-registration via /auth/register is disabled (always 403), so this
# script authenticates only with operator-supplied login credentials.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
import uuid
CREATE_BODY = {
    "name": "New Test User",
    "email": f"newuser{uuid.uuid4().hex[:8]}@test.com",
    "password": os.environ.get("TEST_CREATED_USER_PASSWORD", "") or f"PostmanSmoke!{uuid.uuid4().hex[:12]}",
    "role_id": 3  # viewer role
}

UPDATE_BODY = {
    "name": "New Test User (Updated)"
}

# Keep the live smoke-test credential and per-run unique email out of the
# committed collection example so regenerating the collection does not create noise.
COLLECTION_CREATE_BODY = dict(CREATE_BODY)
COLLECTION_CREATE_BODY["email"] = "newuser@example.com"
COLLECTION_CREATE_BODY["password"] = "{{test_created_user_password}}"


# ==============================================================================
# 2. API CLIENT (No external dependencies)
# ==============================================================================

def make_http_call(method, path, token=None, body=None):
    url = f"{BASE_URL}{path}"
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"

    req = urllib.request.Request(url, method=method, headers=headers)
    if body:
        req.data = json.dumps(body).encode("utf-8")

    try:
        with urllib.request.urlopen(req) as response:
            res_body = response.read().decode()
            try:
                return response.status, json.loads(res_body) if res_body else None
            except json.JSONDecodeError:
                return response.status, res_body if res_body else None
    except urllib.error.HTTPError as e:
        res_body = e.read().decode()
        try:
            return e.code, json.loads(res_body) if res_body else None
        except json.JSONDecodeError:
            return e.code, res_body if res_body else None

# ==============================================================================
# 3. SMOKE TEST RUNNER
# ==============================================================================
# NOTE: Customize this section based on your API's actual endpoints.
# The default below assumes standard CRUD operations.
# For non-CRUD APIs (e.g., auth), you may need to add/remove test calls.

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = os.environ.get("TEST_AUTH_TOKEN")
if token:
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected smoke-test setup.")
elif USE_AUTH:
    # Login with the operator-supplied account (public registration is disabled).
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status != 200:
        print(f"❌ Login failed! Expected 200 per ADR-0005, got {status}. Response: {auth_res}")
        exit(1)

    # Extract token from the standard success envelope: data.token
    token = None
    if isinstance(auth_res, dict):
        data = auth_res.get("data")
        if isinstance(data, dict):
            token = data.get("token")

    if not token:
        print("❌ Could not extract token from login response data.token!")
        print(f"Available keys: {auth_res.keys() if isinstance(auth_res, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

operator_user_id = fetch_operator_user_id(BASE_URL, token)
print("✔ Operator identity loaded for example redaction (identifier not printed).")

# === CUSTOMIZE YOUR TESTS BELOW ===
# All /users endpoints are authenticated and superadmin-only.
# Testing POST /users (create user)
print(f"🧪 Testing POST /{ENTITY_PLURAL} (superadmin only)...")
status_create, example_created = make_http_call("POST", f"/{ENTITY_PLURAL}", token, CREATE_BODY)
if status_create != 200:
    print(f"❌ Expected 200 per ADR-0005, got {status_create}. Response: {example_created}")
    exit(1)

# Extract the created user's ID so mutation tests only touch the smoke-test user
created_user_id = None
if isinstance(example_created, dict):
    created_data = example_created.get("data")
    if isinstance(created_data, dict):
        created_user_id = created_data.get("id")
if not created_user_id:
    print(f"❌ Could not extract user id from create response! Response: {example_created}")
    exit(1)
print(f"✔ Created test user id: {created_user_id}")

# Testing GET /users (list) with default pagination
print(f"🧪 Testing GET /{ENTITY_PLURAL} (superadmin only, default pagination)...")
status_200, example_list = make_http_call("GET", f"/{ENTITY_PLURAL}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
    exit(1)

# Testing GET /users with search parameter
print(f"🧪 Testing GET /{ENTITY_PLURAL} (superadmin only, with search)...")
status_200, example_list_search = make_http_call("GET", f"/{ENTITY_PLURAL}?search=test", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
    exit(1)

# Testing GET /users with include_deleted parameter
print(f"🧪 Testing GET /{ENTITY_PLURAL} (superadmin only, with include_deleted)...")
status_200, example_list_deleted = make_http_call("GET", f"/{ENTITY_PLURAL}?include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_deleted}")
    exit(1)

# Testing GET /users with combined search/include_deleted parameters
print(f"🧪 Testing GET /{ENTITY_PLURAL} (superadmin only, combined filters)...")
status_200, example_list_combined = make_http_call("GET", f"/{ENTITY_PLURAL}?search=test&include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_combined}")
    exit(1)

# Testing GET /users/:id
print(f"🧪 Testing GET /{ENTITY_PLURAL}/{{id}} (superadmin only)...")
status_200, example_single = make_http_call("GET", f"/{ENTITY_PLURAL}/{created_user_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_single}")
    exit(1)

# Testing PUT /users/:id
print(f"🧪 Testing PUT /{ENTITY_PLURAL}/{{id}} (superadmin only)...")
status_200, example_updated = make_http_call("PUT", f"/{ENTITY_PLURAL}/{created_user_id}", token, UPDATE_BODY)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_updated}")
    exit(1)

# Testing DELETE /users/:id (soft delete)
print(f"🧪 Testing DELETE /{ENTITY_PLURAL}/{{id}} (superadmin only)...")
status_200, example_deleted = make_http_call("DELETE", f"/{ENTITY_PLURAL}/{created_user_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_deleted}")
    exit(1)

# Testing POST /users/:id/restore
print(f"🧪 Testing POST /{ENTITY_PLURAL}/{{id}}/restore (superadmin only)...")
status_200, example_restored = make_http_call("POST", f"/{ENTITY_PLURAL}/{created_user_id}/restore", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_restored}")
    exit(1)
# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually; errors use the {"message": ..., "error": {}} shape
example_404 = {"message": f"{ENTITY.capitalize()} not found: <uuid>", "error": {}}


def sanitize_user_examples(value):
    """Redact user names/emails recursively while preserving the captured response shape."""
    if isinstance(value, list):
        return [sanitize_user_examples(item) for item in value]
    if not isinstance(value, dict):
        return value

    sanitized = {key: sanitize_user_examples(item) for key, item in value.items()}
    if "email" in sanitized:
        sanitized["email"] = "user@example.com"
    if "name" in sanitized and "email" in value:
        sanitized["name"] = "Example User"
    return sanitized


example_created_safe = redact_operator_identity(sanitize_user_examples(example_created), operator_user_id)
example_list_safe = redact_operator_identity(sanitize_user_examples(example_list), operator_user_id)
example_list_search_safe = redact_operator_identity(sanitize_user_examples(example_list_search), operator_user_id)
example_list_deleted_safe = redact_operator_identity(sanitize_user_examples(example_list_deleted), operator_user_id)
example_list_combined_safe = redact_operator_identity(sanitize_user_examples(example_list_combined), operator_user_id)
example_single_safe = redact_operator_identity(sanitize_user_examples(example_single), operator_user_id)
example_updated_safe = redact_operator_identity(sanitize_user_examples(example_updated), operator_user_id)
example_restored_safe = redact_operator_identity(sanitize_user_examples(example_restored), operator_user_id)


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================
# NOTE: Customize this section based on your API's actual endpoints.
# The default below assumes standard CRUD operations.
# For non-CRUD APIs (e.g., auth), you may need to add/remove items and set auth_required=False for public endpoints.

def build_pm_request(method, path, body=None, auth_required=True, query_params=None):
    headers = [
        {"key": "Content-Type", "value": "application/json"},
    ]
    if auth_required:
        headers.append({"key": "Authorization", "value": "Bearer {{token}}"})

    url_obj = {
        "raw": f"{{{{base_url}}}}{path}",
        "host": ["{{base_url}}"],
        "path": [p for p in path.split("/") if p]
    }
    
    if query_params:
        query_str = "&".join([f"{k}={v}" for k, v in query_params.items()])
        url_obj["raw"] = f"{{{{base_url}}}}{path}?{query_str}"
        url_obj["query"] = [{"key": k, "value": v} for k, v in query_params.items()]

    req = {
        "method": method,
        "header": headers,
        "url": url_obj
    }
    if body:
        req["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    return req

def pm_item(name, request, responses=None, event=None):
    item = {"name": name, "request": request, "response": responses or []}
    if event:
        item["event"] = event
    return item

def pm_response(name, status, code, body, original_request=None):
    return {
        "name": name,
        "originalRequest": original_request or {},
        "status": status,
        "code": code,
        "_postman_previewlanguage": "json",
        "header": [{"key": "Content-Type", "value": "application/json"}],
        "body": json.dumps(body, indent=2) if body else ""
   }

def load_or_create_collection():
    """Load existing collection or create new one."""
    out_dir = os.path.join(os.path.dirname(__file__), "..", "postman")
    os.makedirs(out_dir, exist_ok=True)
    out_file = os.path.join(out_dir, "api_collection.json")
    
    if os.path.exists(out_file):
        with open(out_file, "r") as f:
            return json.load(f), out_file
    else:
        # Create new collection
        collection = {
            "info": {
                "name": "Badminton Tournament API",
                "description": f"Auto-generated dynamically from live smoke tests.\nExamples are captured from disposable fixtures.",
                "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
            },
            "variable": [
                {"key": "base_url", "value": BASE_URL, "type": "string"},
                {"key": "token", "value": "", "type": "string"},
                {"key": f"{ENTITY}_id", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def ensure_collection_variables(collection):
    """Ensure credential placeholders used by this collection have empty variables."""
    variables = collection.setdefault("variable", [])
    if all(variable.get("key") != "test_created_user_password" for variable in variables):
        variables.append({"key": "test_created_user_password", "value": "", "type": "string"})


def find_or_create_folder(collection, folder_name):
    """Find existing folder or create new one."""
    for item in collection["item"]:
        if item.get("name") == folder_name and "item" in item:
            return item
    
    # Create new folder
    new_folder = {
        "name": folder_name,
        "item": []
    }
    collection["item"].append(new_folder)
    return new_folder

def update_collection_timestamp(collection):
    """Update the collection timestamp."""
    collection["info"]["description"] = f"Auto-generated dynamically from live smoke tests.\nExamples are captured from disposable fixtures."

def build_id_extraction_script(entity, source="list"):
    """Generate Postman test script to extract entity ID from response.
    
    Args:
        entity: Entity name (e.g., 'user', 'tournament')
        source: 'list' to extract from data.items[0].id, 'create' to extract from data.id
    """
    if source == "list":
        extraction_code = "var id = jsonData.data.items[0].id;"
    else:  # create
        extraction_code = "var id = jsonData.data.id;"
    
    return {
        "listen": "test",
        "script": {
            "type": "text/javascript",
            "exec": [
                f"// Automatically extract and set {entity}_id from successful response",
                "if (pm.response.code === 200) {",
                "    try {",
                "        var jsonData = pm.response.json();",
                extraction_code,
                f"        if (id) {{",
                f"            pm.collectionVariables.set('{entity}_id', id);",
                f"            console.log('{entity}_id set successfully: ' + id);",
                "        }",
                "    } catch(e) {",
                "        console.log('Error extracting id: ' + e);",
                "    }",
                "}"
            ]
        }
    }

# === CUSTOMIZE YOUR COLLECTION ITEMS BELOW ===
# Users API: Create, List, Get by ID, Update, Delete, Restore
# Add query_params for list endpoints (e.g., pagination, filtering, search)
# Note: Use 'page_size' not 'limit' to match API parameter names
create_req = build_pm_request("POST", f"/{ENTITY_PLURAL}", COLLECTION_CREATE_BODY)
list_req_default = build_pm_request("GET", f"/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10"})
list_req_search = build_pm_request("GET", f"/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "search": "test"})
list_req_deleted = build_pm_request("GET", f"/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "include_deleted": "true"})
list_req_combined = build_pm_request("GET", f"/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "search": "test", "include_deleted": "true"})
get_req = build_pm_request("GET", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}")
update_req = build_pm_request("PUT", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}", UPDATE_BODY)
delete_req = build_pm_request("DELETE", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}")
restore_req = build_pm_request("POST", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/restore")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
ensure_collection_variables(collection)
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
# All /users endpoints are authenticated and superadmin-only.
folder["item"] = [
    pm_item(f"Create {ENTITY.capitalize()} (superadmin only)", create_req, [
        pm_response("200 OK", "OK", status_create, example_created_safe, create_req),
    ], event=[build_id_extraction_script(ENTITY, source="create")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default) (superadmin only)", list_req_default, [
        pm_response("200 OK", "OK", 200, example_list_safe, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (With Search) (superadmin only)", list_req_search, [
        pm_response("200 OK", "OK", 200, example_list_search_safe, list_req_search),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Include Deleted) (superadmin only)", list_req_deleted, [
        pm_response("200 OK", "OK", 200, example_list_deleted_safe, list_req_deleted),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Combined) (superadmin only)", list_req_combined, [
        pm_response("200 OK", "OK", 200, example_list_combined_safe, list_req_combined),
    ]),
    pm_item(f"Get {ENTITY.capitalize()} by ID (superadmin only)", get_req, [
        pm_response("200 OK", "OK", 200, example_single_safe, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item(f"Update {ENTITY.capitalize()} (superadmin only)", update_req, [
        pm_response("200 OK", "OK", 200, example_updated_safe, update_req),
    ]),
    pm_item(f"Delete {ENTITY.capitalize()} (superadmin only)", delete_req, [
        pm_response("200 OK", "OK", 200, example_deleted, delete_req),
    ]),
    pm_item(f"Restore {ENTITY.capitalize()} (superadmin only)", restore_req, [
        pm_response("200 OK", "OK", 200, example_restored_safe, restore_req),
    ]),
]

# Update collection timestamp
update_collection_timestamp(collection)
# === END CUSTOM COLLECTION ITEMS ===

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)
        
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")