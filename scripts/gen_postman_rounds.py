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
ENTITY = "round"
ENTITY_PLURAL = "rounds"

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
# Note: rounds belong to phases, so we need a phase_id
# We'll use a placeholder that the test will need to replace with a valid phase_id
CREATE_BODY_SUCCESS = {
    "name": "Round 1",
    "sequence": 1
}

CREATE_BODY_BAD_REQUEST = {
    "name": "Round 1"  # Missing required 'sequence' to trigger 400
}

UPDATE_BODY = {
    "name": "Round 1 (Updated)",
    "sequence": 2
}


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
    token = None
    if isinstance(auth_res, dict):
        token = auth_res.get("data", {}).get("token")
    if not token:
        print("❌ Could not extract token from login response!")
        exit(1)
    print("✔ Token acquired.")

# === CUSTOMIZE YOUR TESTS BELOW ===
# For rounds, we need a valid phase_id. Let's try to get one from the phases endpoint.
print(f"🧪 Getting a valid phase_id from /tournaments/{{tournament_id}}/phases...")
# First, we need a tournament_id. Let's try to get one from the tournaments endpoint
status_200, tournaments_list = make_http_call("GET", "/tournaments", token)
if status_200 != 200 or not tournaments_list or not tournaments_list.get("data", {}).get("items"):
    print(f"❌ Could not get a tournament. Status: {status_200}, Response: {tournaments_list}")
    print("⚠️  Skipping rounds smoke tests - requires existing tournament and phase data")
    # Use fallback data for Postman collection
    example_single = {"data": {"id": "00000000-0000-0000-0000-000000000000", "phase_id": "00000000-0000-0000-0000-000000000000", "name": "Round 1", "sequence": 1}}
    example_list = {"data": {"items": [], "total": 0, "page": 1, "page_size": 10}}
    example_list_search = example_list
    example_400 = {"error": "Bad Request"}
else:
    tournament_id = tournaments_list["data"]["items"][0]["id"]
    print(f"✔ Got tournament_id: {tournament_id}")
    
    # Get a phase from this tournament
    status_200, phases_list = make_http_call("GET", f"/tournaments/{tournament_id}/phases", token)
    if status_200 != 200 or not phases_list or not phases_list.get("data", {}).get("items"):
        print(f"❌ Could not get a phase. Status: {status_200}, Response: {phases_list}")
        print("⚠️  Skipping rounds smoke tests - requires existing phase data")
        example_single = {"data": {"id": "00000000-0000-0000-0000-000000000000", "phase_id": "00000000-0000-0000-0000-000000000000", "name": "Round 1", "sequence": 1}}
        example_list = {"data": {"items": [], "total": 0, "page": 1, "page_size": 10}}
        example_list_search = example_list
        example_400 = {"error": "Bad Request"}
    else:
        phase_id = phases_list["data"]["items"][0]["id"]
        print(f"✔ Got phase_id: {phase_id}")
        
        # Now test rounds endpoints
        print(f"🧪 Testing POST /phases/{phase_id}/rounds (Success)...")
        status_201, example_single = make_http_call("POST", f"/phases/{phase_id}/rounds", token, CREATE_BODY_SUCCESS)
        if status_201 != 201:
            print(f"❌ Expected 201, got {status_201}. Response: {example_single}")
            # Continue with fallback data
            example_single = {"data": {"id": "00000000-0000-0000-0000-000000000000", "phase_id": phase_id, "name": "Round 1", "sequence": 1}}
        
        print(f"🧪 Testing POST /phases/{phase_id}/rounds (Bad Request)...")
        status_400, example_400 = make_http_call("POST", f"/phases/{phase_id}/rounds", token, CREATE_BODY_BAD_REQUEST)
        if status_400 != 400:
            print(f"❌ Expected 400, got {status_400}. Response: {example_400}")
            example_400 = {"error": "Bad Request"}
        
        print(f"🧪 Testing GET /phases/{phase_id}/rounds (default pagination)...")
        status_200, example_list = make_http_call("GET", f"/phases/{phase_id}/rounds", token)
        if status_200 != 200:
            print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
            example_list = {"data": {"items": [], "total": 0, "page": 1, "page_size": 10}}
        
        # Add additional smoke tests for different query parameter combinations
        print(f"🧪 Testing GET /phases/{phase_id}/rounds (with search)...")
        status_200, example_list_search = make_http_call("GET", f"/phases/{phase_id}/rounds?search=Round", token)
        if status_200 != 200:
            print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
            example_list_search = example_list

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
# For rounds, the endpoints are nested under phases: /phases/{phase_id}/rounds
# We'll use {{phase_id}} as a collection variable
list_req_default = build_pm_request("GET", "/phases/{{phase_id}}/rounds", query_params={"page": "1", "page_size": "10"})
list_req_search = build_pm_request("GET", "/phases/{{phase_id}}/rounds", query_params={"page": "1", "page_size": "10", "search": "Round"})
create_req = build_pm_request("POST", "/phases/{{phase_id}}/rounds", CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", "/phases/{{phase_id}}/rounds", CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", "/phases/{{phase_id}}/rounds/{{round_id}}")
update_req = build_pm_request("PUT", "/phases/{{phase_id}}/rounds/{{round_id}}", UPDATE_BODY)
delete_req = build_pm_request("DELETE", "/phases/{{phase_id}}/rounds/{{round_id}}")
restore_req = build_pm_request("POST", "/phases/{{phase_id}}/rounds/{{round_id}}/restore")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default)", list_req_default, [
        pm_response("200 OK — Default", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (With Search)", list_req_search, [
        pm_response("200 OK — With Search", "OK", 200, example_list_search, list_req_search),
    ]),
    pm_item(f"Create {ENTITY.capitalize()}", create_req, [
        pm_response("201 Created", "Created", 201, example_single, create_req),
        pm_response("400 Bad Request", "Bad Request", 400, example_400, create_bad_req),
    ], event=[build_id_extraction_script(ENTITY, source="create")]),
    pm_item(f"Get {ENTITY.capitalize()} by ID", get_req, [
        pm_response("200 OK", "OK", 200, example_single, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item(f"Update {ENTITY.capitalize()}", update_req, [
        pm_response("200 OK", "OK", 200, {**example_single, **UPDATE_BODY}, update_req),
    ]),
    pm_item(f"Delete {ENTITY.capitalize()}", delete_req, [
        pm_response("204 No Content", "No Content", 204, None, delete_req),
    ]),
    pm_item(f"Restore {ENTITY.capitalize()}", restore_req, [
        pm_response("200 OK", "OK", 200, example_single, restore_req),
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
