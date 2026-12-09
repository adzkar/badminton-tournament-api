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
ENTITY = "prize-rank"
ENTITY_VARIABLE = "prize_rank"
ENTITY_PLURAL = "prize-ranks"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = "prize-ranks"

# Auth Configuration
# Public self-registration is disabled; use an existing admin/superadmin account.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Postman Collection (use collection variables) ---
CREATE_BODY_SUCCESS = {
    "rank": 1,
    "pair_id": "{{pair_id}}"
}

CREATE_BODY_BAD_REQUEST = {
    "rank": 0,
    "pair_id": "{{pair_id}}"
}

UPDATE_BODY = {
    "rank": 2
}

# Mark as paid (ADR-0014): amounts are system-calculated; only the payment
# method of the payout ledger rows is client input.
MARK_PAID_BODY = {
    "payment_method": "cash"
}

NOT_FOUND_EXAMPLE_ID = "00000000-0000-0000-0000-000000000000"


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


def require_error_envelope(response, label):
    """Require captured error examples to use the standard message/error envelope."""
    error = response.get("error") if isinstance(response, dict) else None
    if not isinstance(response, dict) or not isinstance(response.get("message"), str) or error != {}:
        print(f"❌ Expected {label} error response to use message/error object shape. Response: {response}")
        exit(1)

# ==============================================================================
# 3. SMOKE TEST RUNNER
# ==============================================================================
# These unprefixed endpoints are the protected administrative API. They require
# an admin or superadmin actor with access to the tournament in the path.

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = os.environ.get("TEST_AUTH_TOKEN")
if token:
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected smoke-test setup.")
elif USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status != 200:
        print(f"❌ Login failed! Expected 200, got {status}. Response: {auth_res}")
        exit(1)

    token = None
    if isinstance(auth_res, dict):
        token = auth_res.get("token") or auth_res.get("access_token")
        if not token and "data" in auth_res:
            data = auth_res["data"]
            if isinstance(data, dict):
                token = data.get("token") or data.get("access_token")

    if not token:
        print("❌ Could not extract token from login response!")
        print(f"Available keys: {auth_res.keys() if isinstance(auth_res, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

# === SETUP: Create tournament, community, players, and player pair ===

print("🧪 Creating a tournament for smoke test...")
tournament_create_body = {
    "name": "Test Tournament for Prize Ranks",
    "started_at": "2026-06-15",
    "ended_at": "2026-06-20",
    "registration_fee": 50000,
    "shuttle_deposit": 20000,
    "shuttle_price": 5000,
    "status": "draft"
}
status_tourn, tourn_res = make_http_call("POST", "/tournaments", token, tournament_create_body)
if status_tourn != 200:
    print(f"❌ Failed to create tournament. Expected 200, got {status_tourn}. Response: {tourn_res}")
    exit(1)
tournament_id = tourn_res.get("data", {}).get("id") if isinstance(tourn_res, dict) else None
if not tournament_id:
    print("❌ Could not extract tournament_id from response")
    exit(1)
print(f"✔ Tournament created with ID: {tournament_id}")

print("🧪 Creating a community for smoke test...")
community_create_body = {"name": "Test Community"}
status_comm, comm_res = make_http_call("POST", f"/tournaments/{tournament_id}/communities", token, community_create_body)
if status_comm != 200:
    print(f"❌ Failed to create community. Expected 200, got {status_comm}. Response: {comm_res}")
    exit(1)
community_id = comm_res.get("data", {}).get("id") if isinstance(comm_res, dict) else None
if not community_id:
    print("❌ Could not extract community_id from response")
    exit(1)
print(f"✔ Community created with ID: {community_id}")

print("🧪 Creating players for smoke test...")
player1_body = {"community_id": community_id, "name": "Player One", "phone": "+1234567890"}
status_p1, p1_res = make_http_call("POST", f"/tournaments/{tournament_id}/players", token, player1_body)
if status_p1 != 200:
    print(f"❌ Failed to create player 1. Expected 200, got {status_p1}. Response: {p1_res}")
    exit(1)
player1_id = p1_res.get("data", {}).get("id") if isinstance(p1_res, dict) else None

player2_body = {"community_id": community_id, "name": "Player Two", "phone": "+0987654321"}
status_p2, p2_res = make_http_call("POST", f"/tournaments/{tournament_id}/players", token, player2_body)
if status_p2 != 200:
    print(f"❌ Failed to create player 2. Expected 200, got {status_p2}. Response: {p2_res}")
    exit(1)
player2_id = p2_res.get("data", {}).get("id") if isinstance(p2_res, dict) else None
print(f"✔ Players created with IDs: {player1_id}, {player2_id}")

print("🧪 Creating player pair for smoke test...")
pair_create_body = {"player1_id": player1_id, "player2_id": player2_id, "status": "active"}
status_pair, pair_res = make_http_call("POST", f"/tournaments/{tournament_id}/player-pairs", token, pair_create_body)
if status_pair != 200:
    print(f"❌ Failed to create player pair. Expected 200, got {status_pair}. Response: {pair_res}")
    exit(1)
pair_id = pair_res.get("data", {}).get("id") if isinstance(pair_res, dict) else None
if not pair_id:
    print("❌ Could not extract pair_id from response")
    exit(1)
print(f"✔ Player pair created with ID: {pair_id}")

# Prize-rank money is calculated from the tournament's prize configuration, so
# both ranks used below must be configured first.
print("🧪 Creating prize configurations for smoke test...")
for rank, amount in ((1, 3000000), (2, 1500000)):
    config_body = {"rank": rank, "amount": amount}
    status_config, config_res = make_http_call("POST", f"/tournaments/{tournament_id}/prize-configs", token, config_body)
    if status_config != 200:
        print(f"❌ Failed to create prize config. Expected 200, got {status_config}. Response: {config_res}")
        exit(1)

# === ACTUAL PRIZE RANK TESTS ===

CREATE_BODY_SUCCESS_TEST = {
    "rank": 1,
    "pair_id": pair_id
}

CREATE_BODY_BAD_REQUEST_TEST = {
    "rank": 0,
    "pair_id": pair_id
}

UPDATE_BODY_TEST = {
    "rank": 2
}

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Success)...")
status_create, example_single = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}", token, CREATE_BODY_SUCCESS_TEST)
if status_create != 200:
    print(f"❌ Expected 200, got {status_create}. Response: {example_single}")
    exit(1)
prize_rank_id = example_single.get("data", {}).get("id") if isinstance(example_single, dict) else None
if not prize_rank_id:
    print(f"❌ Could not extract prize-rank id from create response: {example_single}")
    exit(1)
print(f"✔ Prize rank created. ID: {prize_rank_id}")

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Bad Request)...")
status_400, example_400 = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}", token, CREATE_BODY_BAD_REQUEST_TEST)
if status_400 != 400:
    print(f"❌ Expected 400, got {status_400}. Response: {example_400}")
    exit(1)
require_error_envelope(example_400, "create bad-request")

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (default pagination)...")
status_200, example_list = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Get by ID)...")
status_200, example_get = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_get}")
    exit(1)

print(f"🧪 Testing PUT /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Update)...")
status_200, example_update = make_http_call("PUT", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}", token, UPDATE_BODY_TEST)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_update}")
    exit(1)

print(f"🧪 Testing DELETE /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Delete)...")
status_delete, example_delete = make_http_call("DELETE", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}", token)
if status_delete != 200:
    print(f"❌ Expected 200, got {status_delete}. Response: {example_delete}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (include_deleted)...")
status_200, example_list_deleted = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_deleted}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}}/restore (Restore)...")
status_restore, example_restore = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}/restore", token)
if status_restore != 200:
    print(f"❌ Expected 200, got {status_restore}. Response: {example_restore}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}}/mark-paid (Mark Paid)...")
status_paid, example_mark_paid = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}/mark-paid", token, MARK_PAID_BODY)
if status_paid != 200:
    print(f"❌ Expected 200, got {status_paid}. Response: {example_mark_paid}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}}/mark-paid (Already Paid)...")
status_409, example_already_paid = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}/mark-paid", token, MARK_PAID_BODY)
if status_409 != 409:
    print(f"❌ Expected 409, got {status_409}. Response: {example_already_paid}")
    exit(1)
require_error_envelope(example_already_paid, "mark-paid conflict")

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}}/void-payout (Void Payout)...")
status_void, example_void = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{prize_rank_id}/void-payout", token)
if status_void != 200:
    print(f"❌ Expected 200, got {status_void}. Response: {example_void}")
    exit(1)

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually to avoid creating/deleting unnecessary data during the run
example_404 = {
    "message": f"Prize rank not found: {NOT_FOUND_EXAMPLE_ID}",
    "error": {}
}


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================
# The generated requests use the unprefixed protected admin/superadmin
# tournament-scoped API; prize-rank data has no public variant.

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
                {"key": "tournament_id", "value": "", "type": "string"},
                {"key": "pair_id", "value": "", "type": "string"},
                {"key": f"{ENTITY_VARIABLE}_id", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def update_collection_variables(collection):
    """Ensure collection has all required variables."""
    existing_keys = {v["key"] for v in collection.get("variable", [])}
    required_vars = [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string"},
        {"key": "tournament_id", "value": "", "type": "string"},
        {"key": "pair_id", "value": "", "type": "string"},
        {"key": f"{ENTITY_VARIABLE}_id", "value": "", "type": "string"}
    ]

    if "variable" not in collection:
        collection["variable"] = []

    for var in required_vars:
        if var["key"] not in existing_keys:
            collection["variable"].append(var)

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

# === COLLECTION ITEMS: /tournaments/{tournament_id}/prize-ranks ===
list_req_default = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10"})
list_req_deleted = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "include_deleted": "true"})
create_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}")
update_req = build_pm_request("PUT", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}", UPDATE_BODY)
delete_req = build_pm_request("DELETE", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}")
restore_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}/restore")
mark_paid_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}/mark-paid", MARK_PAID_BODY)
void_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY_VARIABLE}_id}}}}/void-payout")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
update_collection_variables(collection)
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.replace('-', ' ').title()} (Default)", list_req_default, [
        pm_response("200 OK", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY_VARIABLE, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.replace('-', ' ').title()} (Include Deleted)", list_req_deleted, [
        pm_response("200 OK", "OK", 200, example_list_deleted, list_req_deleted),
    ]),
    pm_item(f"Create {ENTITY.replace('-', ' ').title()}", create_req, [
        pm_response("200 OK", "OK", 200, example_single, create_req),
        pm_response("400 Bad Request", "Bad Request", 400, example_400, create_bad_req),
    ], event=[build_id_extraction_script(ENTITY_VARIABLE, source="create")]),
    pm_item(f"Get {ENTITY.replace('-', ' ').title()} by ID", get_req, [
        pm_response("200 OK", "OK", 200, example_get, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item(f"Update {ENTITY.replace('-', ' ').title()}", update_req, [
        pm_response("200 OK", "OK", 200, example_update, update_req),
    ]),
    pm_item(f"Delete {ENTITY.replace('-', ' ').title()}", delete_req, [
        pm_response("200 OK", "OK", 200, example_delete, delete_req),
    ]),
    pm_item(f"Restore {ENTITY.replace('-', ' ').title()}", restore_req, [
        pm_response("200 OK", "OK", 200, example_restore, restore_req),
    ]),
    pm_item(f"Mark {ENTITY.replace('-', ' ').title()} Paid", mark_paid_req, [
        pm_response("200 OK", "OK", 200, example_mark_paid, mark_paid_req),
        pm_response("409 Conflict", "Conflict", 409, example_already_paid, mark_paid_req),
    ]),
    pm_item(f"Void {ENTITY.replace('-', ' ').title()} Payout", void_req, [
        pm_response("200 OK", "OK", 200, example_void, void_req),
    ]),
]

# Update collection timestamp
update_collection_timestamp(collection)
# === END COLLECTION ITEMS ===

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)
        
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")