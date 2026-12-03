#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Player Pairs.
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
ENTITY = "player_pair"
ENTITY_PLURAL = "player-pairs"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = ENTITY_PLURAL

# Auth Configuration
USE_AUTH = True
REGISTER_PATH = "/auth/register"
LOGIN_PATH = "/auth/login"
REGISTER_PAYLOAD = {
    "email": os.environ.get("TEST_REGISTER_EMAIL", ""),
    "password": os.environ.get("TEST_REGISTER_PASSWORD", ""),
    "name": "Super Admin"
}
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# These will be dynamically replaced with environment variables in the Postman collection
CREATE_BODY_SUCCESS = {
    "player1_id": "{{player1_id}}",
    "player2_id": "{{player2_id}}",
    "status": "active"
}

CREATE_BODY_BAD_REQUEST = {
    # Missing required player1_id, player2_id, and status to trigger 400
}

UPDATE_BODY = {
    "player1_id": "{{player1_id}}",
    "player2_id": "{{player2_id}}",
    "status": "inactive"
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

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = None
if USE_AUTH:
    # First, try to register a user (may fail if already exists, that's ok)
    print(f"🔑 Registering user via {REGISTER_PATH}...")
    status_reg, reg_res = make_http_call("POST", REGISTER_PATH, body=REGISTER_PAYLOAD)
    if status_reg not in (200, 201):
        print(f"⚠️ Register returned {status_reg} (user may already exist). Response: {reg_res}")
    
    # Now login
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status not in (200, 201):
        print(f"❌ Login failed! Status: {status}, Response: {auth_res}")
        exit(1)

    # Extract token - try different response structures
    token = None
    if isinstance(auth_res, dict):
        token = auth_res.get("token") or auth_res.get("access_token")
        # Check if token is in data field
        if not token and "data" in auth_res:
            data = auth_res["data"]
            if isinstance(data, dict):
                token = data.get("token") or data.get("access_token")

    if not token:
        print("❌ Could not extract token from login response!")
        print(f"Available keys: {auth_res.keys() if isinstance(auth_res, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

# === CUSTOM SMOKE TEST FOR PLAYER_PAIRS ===
# Get tournament_id from tournaments list
print(f"🧪 Getting tournament from tournaments list...")
status_tourn, tourn_list = make_http_call("GET", "/tournaments?page=1&page_size=10", token)
if status_tourn != 200:
    print(f"❌ Failed to get tournaments. Status: {status_tourn}, Response: {tourn_list}")
    exit(1)

# Extract tournament_id from the first tournament in the list
tournaments = tourn_list.get("data", {}).get("items", []) if isinstance(tourn_list, dict) else []
if not tournaments:
    print("❌ No tournaments found. Please create a tournament first.")
    exit(1)
tournament_id = tournaments[0].get("id")
if not tournament_id:
    print("❌ Could not extract tournament_id from tournament list")
    exit(1)
print(f"✔ Using tournament_id: {tournament_id}")

# Get players from players list
print(f"🧪 Getting players from players list...")
status_players, players_list = make_http_call("GET", f"/tournaments/{tournament_id}/players?page=1&page_size=10", token)
if status_players != 200:
    print(f"❌ Failed to get players. Status: {status_players}, Response: {players_list}")
    exit(1)

# Extract player ids
players = players_list.get("data", {}).get("items", []) if isinstance(players_list, dict) else []
player_ids = [p.get("id") for p in players if p.get("id")]

# If we have fewer than 2 players, create them
if len(player_ids) < 2:
    print(f"⚠️ Only {len(player_ids)} player(s) found. Creating additional players...")
    
    # First, create a community if needed
    print(f"🧪 Creating a community for smoke test...")
    community_create_body = {
        "name": "Test Community for Player Pairs"
    }
    status_comm, comm_res = make_http_call("POST", f"/tournaments/{tournament_id}/communities", token, community_create_body)
    if status_comm not in (200, 201):
        print(f"❌ Failed to create community. Status: {status_comm}, Response: {comm_res}")
        exit(1)
    community_id = comm_res.get("data", {}).get("id") if isinstance(comm_res, dict) else None
    if not community_id:
        print("❌ Could not extract community_id from response")
        exit(1)
    print(f"✔ Community created with ID: {community_id}")
    
    # Create players until we have at least 2
    for i in range(len(player_ids), 2):
        player_create_body = {
            "community_id": community_id,
            "name": f"Test Player {i+1}",
            "phone": f"+123456789{i}"
        }
        print(f"🧪 Creating player {i+1}...")
        status_p, player_res = make_http_call("POST", f"/tournaments/{tournament_id}/players", token, player_create_body)
        if status_p not in (200, 201):
            print(f"❌ Failed to create player. Status: {status_p}, Response: {player_res}")
            exit(1)
        new_player_id = player_res.get("data", {}).get("id") if isinstance(player_res, dict) else None
        if new_player_id:
            player_ids.append(new_player_id)
            print(f"✔ Player created with ID: {new_player_id}")
    
    # Refresh player list to get updated data
    status_players, players_list = make_http_call("GET", f"/tournaments/{tournament_id}/players?page=1&page_size=10", token)
    if status_players != 200:
        print(f"❌ Failed to refresh players list. Status: {status_players}, Response: {players_list}")
        exit(1)
    players = players_list.get("data", {}).get("items", []) if isinstance(players_list, dict) else []
    player_ids = [p.get("id") for p in players if p.get("id")]

if len(player_ids) < 2:
    print("❌ Still have fewer than 2 players after attempting to create them.")
    exit(1)

player1_id = player_ids[0]
player2_id = player_ids[1]
print(f"✔ Using player1_id: {player1_id}, player2_id: {player2_id}")

# Now use these IDs for player_pair tests
CREATE_BODY_SUCCESS_TEST = {
    "player1_id": player1_id,
    "player2_id": player2_id,
    "status": "active"
}

CREATE_BODY_BAD_REQUEST_TEST = {
    # Missing required player1_id, player2_id, and status to trigger 400
}

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Success)...")
status_201, example_single = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}", token, CREATE_BODY_SUCCESS_TEST)
if status_201 not in (200, 201):
    print(f"❌ Expected 200 or 201, got {status_201}. Response: {example_single}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Bad Request)...")
status_400, example_400 = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}", token, CREATE_BODY_BAD_REQUEST_TEST)
if status_400 != 400:
    print(f"❌ Expected 400, got {status_400}. Response: {example_400}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (default pagination)...")
status_200, example_list = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (with include_deleted)...")
status_200, example_list_deleted = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_deleted}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (with search)...")
status_200, example_list_search = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&search=test", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
    exit(1)
# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually to avoid creating/deleting unnecessary data during the run
example_404 = {"error": f"{ENTITY} with id 999999 not found"}


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================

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
                {"key": "player1_id", "value": "", "type": "string"},
                {"key": "player2_id", "value": "", "type": "string"},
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

def update_collection_variables(collection):
    """Ensure collection has tournament_id, player1_id, and player2_id variables."""
    existing_keys = {v["key"] for v in collection.get("variable", [])}
    required_vars = [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string"},
        {"key": "tournament_id", "value": "", "type": "string"},
        {"key": "player1_id", "value": "", "type": "string"},
        {"key": "player2_id", "value": "", "type": "string"},
        {"key": f"{ENTITY}_id", "value": "", "type": "string"}
    ]
    
    if "variable" not in collection:
        collection["variable"] = []
    
    for var in required_vars:
        if var["key"] not in existing_keys:
            collection["variable"].append(var)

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
# For player_pairs, tournament_id is a path parameter
list_req_default = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10"})
list_req_search = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "search": "test"})
list_req_deleted = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "include_deleted": "true"})
create_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}")
update_req = build_pm_request("PUT", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}", UPDATE_BODY)
delete_req = build_pm_request("DELETE", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}")
restore_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/restore")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
update_collection_variables(collection)
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default)", list_req_default, [
        pm_response("200 OK — Default", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (With Search)", list_req_search, [
        pm_response("200 OK", "OK", 200, example_list_search, list_req_search),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Include Deleted)", list_req_deleted, [
        pm_response("200 OK — Include Deleted", "OK", 200, example_list_deleted, list_req_deleted),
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
