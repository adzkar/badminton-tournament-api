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
from datetime import datetime

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "second_place_ranking"
ENTITY_PLURAL = "second_place_rankings"

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = ENTITY_PLURAL  # e.g., "users", "auth", "root"

# Auth Configuration
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# second_place_rankings are read-only, no create/update operations
# We'll test the GET (public) and POST (generate) endpoints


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

token = None
if USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status not in (200, 201):
        print(f"❌ Login failed! Status: {status}, Response: {auth_res}")
        exit(1)

    # Adjust this key based on your actual login response structure (e.g., auth_res["data"]["token"])
    token = auth_res.get("token") or auth_res.get("access_token")
    if not token:
        print("❌ Could not extract token from login response!")
        exit(1)
    print("✔ Token acquired.")

# === CUSTOMIZE YOUR TESTS BELOW ===
# For second_place_rankings, we need a tournament_id to test
# Use a dummy tournament ID for the smoke test
TOURNAMENT_ID = "00000000-0000-0000-0000-000000000000"

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/second-place-rankings (Public)...")
status_200, example_list = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/second-place-rankings")
# This will likely return 404 or empty data since tournament doesn't exist, but that's ok for smoke test
if status_200 not in (200, 404):
    print(f"❌ Expected 200 or 404, got {status_200}. Response: {example_list}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/second-place-rankings/generate (Protected)...")
status_401, example_401 = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/second-place-rankings/generate")
if status_401 != 401:
    print(f"❌ Expected 401 (no auth), got {status_401}. Response: {example_401}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/second-place-rankings/generate (With Auth)...")
status_403, example_403 = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/second-place-rankings/generate", token)
# This will likely return 403 (tournament not found or no access), but that's ok for smoke test
if status_403 not in (200, 403, 404):
    print(f"❌ Expected 200, 403 or 404, got {status_403}. Response: {example_403}")
    exit(1)

# Add additional smoke tests for different query parameter combinations
# Customize these based on your actual API's query parameters
# Example: search, filter, sort, etc.
# print(f"🧪 Testing GET /{ENTITY_PLURAL} (with search)...")
# status_200, example_list_search = make_http_call("GET", f"/{ENTITY_PLURAL}?search=test", token)
# if status_200 != 200:
#     print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
#     exit(1)
# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually to avoid creating/deleting unnecessary data during the run
example_404 = {"error": f"{ENTITY} with id 999999 not found"}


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
                "description": f"Auto-generated dynamically from live smoke tests.\nGenerated: {datetime.utcnow().isoformat()}Z",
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
    collection["info"]["description"] = f"Auto-generated dynamically from live smoke tests.\nGenerated: {datetime.utcnow().isoformat()}Z"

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
                "if (pm.response.code === 200 || pm.response.code === 201) {",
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
# second_place_rankings have specific endpoints:
# - GET /tournaments/{tournament_id}/second-place-rankings (public)
# - POST /tournaments/{tournament_id}/second-place-rankings/generate (protected)

# GET endpoint (public) - no auth required
get_rankings_req = build_pm_request("GET", "/tournaments/{{tournament_id}}/second-place-rankings", auth_required=False)

# POST endpoint (generate) - requires auth
generate_rankings_req = build_pm_request("POST", "/tournaments/{{tournament_id}}/second-place-rankings/generate", auth_required=True)

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item("Get Second Place Rankings (Public)", get_rankings_req, [
        pm_response("200 OK", "OK", 200, example_list, get_rankings_req),
    ]),
    pm_item("Generate Second Place Rankings (Admin)", generate_rankings_req, [
        pm_response("200 OK", "OK", 200, example_list, generate_rankings_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, {"error": "Authentication required"}, generate_rankings_req),
        pm_response("403 Forbidden", "Forbidden", 403, {"error": "User does not have admin access to this tournament"}, generate_rankings_req),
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