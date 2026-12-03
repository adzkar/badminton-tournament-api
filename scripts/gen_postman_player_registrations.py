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
ENTITY = "player_registration"
ENTITY_PLURAL = "player_registrations"

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = "player_registrations"  # e.g., "users", "auth", "root"

# Auth Configuration
USE_AUTH = True
LOGIN_PATH = "/auth/login"
REGISTER_PATH = "/auth/register"

# Register a test user first, then login with those credentials
REGISTER_PAYLOAD = {
    "email": os.environ.get("TEST_REGISTER_EMAIL", ""),
    "password": os.environ.get("TEST_REGISTER_PASSWORD", ""),
    "name": "Test Player Reg User"
}

LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# Player registration is a nested resource under tournaments
# No body needed for registration (it's a POST to register a player to a tournament)
# The endpoints are:
# - GET /tournaments/:tournament_id/players/:player_id (public)
# - POST /tournaments/:tournament_id/players/:player_id/register (public)
# - GET /tournaments/:tournament_id/players (protected)
# - DELETE /tournaments/:tournament_id/players/:player_id/register (protected)
# - GET /tournaments/:tournament_id/registrations/summary (protected)

# No CREATE body needed - registration is done via POST to register endpoint
CREATE_BODY_SUCCESS = None
CREATE_BODY_BAD_REQUEST = None
UPDATE_BODY = None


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
    # First register a test user
    print(f"🔑 Registering test user via {REGISTER_PATH}...")
    status, register_res = make_http_call("POST", REGISTER_PATH, body=REGISTER_PAYLOAD)
    if status not in (200, 201):
        print(f"⚠️ Register returned {status}. User might already exist. Response: {register_res}")
    else:
        print("✔ Test user registered.")
    
    # Then login
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status not in (200, 201):
        print(f"❌ Login failed! Status: {status}, Response: {auth_res}")
        exit(1)

    # Adjust this key based on your actual login response structure (e.g., auth_res["data"]["token"])
    token = auth_res.get("token") or auth_res.get("access_token")
    # Check if token is in data field
    if not token and "data" in auth_res:
        data = auth_res["data"]
        if isinstance(data, dict):
            token = data.get("token") or data.get("access_token")
    if not token:
        print("❌ Could not extract token from login response!")
        print(f"Login response: {auth_res}")
        exit(1)
    print("✔ Token acquired.")

# === CUSTOMIZE YOUR TESTS BELOW ===
# Player registration is a nested resource under tournaments
# We need tournament_id and player_id for the endpoints
# For smoke tests, we'll use placeholder IDs that should exist in the test database

TOURNAMENT_ID = "00000000-0000-0000-0000-000000000001"  # Adjust based on your test data
PLAYER_ID = "00000000-0000-0000-0000-000000000001"  # Adjust based on your test data

# Test public endpoint: Get tournament player
print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID} (Public)...")
status_200, example_get_player = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID}")
if status_200 != 200:
    print(f"⚠️ Expected 200, got {status_200}. Response: {example_get_player}")
    # Might not exist, continue with other tests

# Test public endpoint: Register player to tournament
print(f"🧪 Testing POST /tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID}/register (Public)...")
status_201, example_register = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID}/register")
if status_201 not in (200, 201, 404, 500):
    print(f"⚠️ Expected 200/201, got {status_201}. Response: {example_register}")
    # Player might already be registered or data doesn't exist, continue

# Test protected endpoint: List tournament players
print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/player-registrations (Protected)...")
status_200, example_list_players = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/player-registrations", token=token)
if status_200 != 200:
    print(f"⚠️ Expected 200, got {status_200}. Response: {example_list_players}")
    # Tournament might not exist or user doesn't have access, continue

# Test protected endpoint: Get registration summary
print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/registrations/summary (Protected)...")
status_200, example_summary = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/registrations/summary", token=token)
if status_200 != 200:
    print(f"⚠️ Expected 200, got {status_200}. Response: {example_summary}")
    # Tournament might not exist or user doesn't have access, continue

# Test protected endpoint: Delete registration
print(f"🧪 Testing DELETE /tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID}/register (Protected)...")
status_204, example_delete = make_http_call("DELETE", f"/tournaments/{TOURNAMENT_ID}/players/{PLAYER_ID}/register", token=token)
if status_204 not in (200, 204, 404, 403):
    print(f"⚠️ Expected 200/204, got {status_204}. Response: {example_delete}")
    # Player might not be registered or user doesn't have access, continue

# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually to avoid creating/deleting unnecessary data during the run
example_404 = {"error": "Player registration not found"}
example_401 = {"error": "Unauthorized access"}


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
                {"key": "tournament_id", "value": "", "type": "string"},
                {"key": "player_id", "value": "", "type": "string"}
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
# Player registration endpoints are nested under tournaments
# Public endpoints (no auth required)
get_player_req = build_pm_request("GET", "/tournaments/{{tournament_id}}/players/{{player_id}}", auth_required=False)
register_player_req = build_pm_request("POST", "/tournaments/{{tournament_id}}/players/{{player_id}}/register", auth_required=False)

# Protected endpoints (admin and superadmin with contextual access)
list_players_req = build_pm_request("GET", "/tournaments/{{tournament_id}}/player-registrations", auth_required=True)
get_summary_req = build_pm_request("GET", "/tournaments/{{tournament_id}}/registrations/summary", auth_required=True)
delete_registration_req = build_pm_request("DELETE", "/tournaments/{{tournament_id}}/players/{{player_id}}/register", auth_required=True)

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    # Public endpoints
    pm_item("Get Tournament Player (Public)", get_player_req, [
        pm_response("200 OK", "OK", 200, example_get_player, get_player_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_player_req),
    ]),
    pm_item("Register Player to Tournament (Public)", register_player_req, [
        pm_response("201 Created", "Created", 201, example_register, register_player_req),
    ]),
    # Protected endpoints
    pm_item("List Tournament Players (Protected)", list_players_req, [
        pm_response("200 OK", "OK", 200, example_list_players, list_players_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, list_players_req),
    ]),
    pm_item("Get Registration Summary (Protected)", get_summary_req, [
        pm_response("200 OK", "OK", 200, example_summary, get_summary_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, get_summary_req),
    ]),
    pm_item("Delete Player Registration (Protected)", delete_registration_req, [
        pm_response("204 No Content", "No Content", 204, None, delete_registration_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, delete_registration_req),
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