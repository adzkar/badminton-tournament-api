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

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "transaction_type"
ENTITY_PLURAL = "transaction_types"

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = "transaction-types"  # e.g., "users", "auth", "root"

# Auth Configuration
# Public self-registration via /auth/register is disabled (always 403), so this
# script authenticates only with operator-supplied login credentials.
# Note: /transaction-types endpoints require the admin or superadmin role.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# Transaction types are read-only reference data - only GET endpoints, no mutation payloads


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

# === CUSTOMIZE YOUR TESTS BELOW ===
# transaction_types is read-only (admin or superadmin) - only GET endpoints
print(f"🧪 Testing GET /{FOLDER_NAME} (admin or superadmin, default pagination)...")
status_200, example_list = make_http_call("GET", f"/{FOLDER_NAME}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
    exit(1)

print(f"🧪 Testing GET /{FOLDER_NAME} (admin or superadmin, with search)...")
status_200, example_list_search = make_http_call("GET", f"/{FOLDER_NAME}?search=fee", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
    exit(1)

transaction_type_items = example_list.get("data", {}).get("items", []) if isinstance(example_list, dict) else []
if not transaction_type_items:
    print("❌ Transaction type list is empty; seeded reference data is required for the detail smoke test.")
    exit(1)
transaction_type_id = transaction_type_items[0].get("id")
print(f"🧪 Testing GET /{FOLDER_NAME}/{transaction_type_id} (admin or superadmin, single item)...")
status_200, example_single = make_http_call("GET", f"/{FOLDER_NAME}/{transaction_type_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_single}")
    exit(1)
# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually; errors use the {"message": ..., "error": {}} shape
example_404 = {"message": "Transaction type not found: <id>", "error": {}}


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
# transaction_types is read-only - only GET endpoints
# Add query_params for list endpoints (e.g., pagination, filtering, search)
# IMPORTANT: Verify parameter names match your API's actual query params
# Common patterns: page/page_size, search, filter, sort, include_deleted, etc.
# Note: Use 'page_size' not 'limit' to match common API conventions
list_req_default = build_pm_request("GET", f"/{FOLDER_NAME}", query_params={"page": "1", "page_size": "10"})
list_req_search = build_pm_request("GET", f"/{FOLDER_NAME}", query_params={"page": "1", "page_size": "10", "search": "fee"})
get_req = build_pm_request("GET", f"/{FOLDER_NAME}/{{{{transaction_type_id}}}}")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
existing_variable_keys = {variable.get("key") for variable in collection.get("variable", [])}
if "transaction_type_id" not in existing_variable_keys:
    collection.setdefault("variable", []).append({"key": "transaction_type_id", "value": "", "type": "string"})
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder (read-only endpoints only)
# /transaction-types endpoints are authenticated and require the admin or superadmin role.
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.replace('_', ' ').title()} (Default) (admin or superadmin)", list_req_default, [
        pm_response("200 OK — Default", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script("transaction_type", source="list")]),
    pm_item(f"List {ENTITY_PLURAL.replace('_', ' ').title()} (With Search) (admin or superadmin)", list_req_search, [
        pm_response("200 OK — With Search", "OK", 200, example_list_search, list_req_search),
    ]),
    pm_item(f"Get {ENTITY.replace('_', ' ').title()} by ID (admin or superadmin)", get_req, [
        pm_response("200 OK", "OK", 200, example_single, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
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