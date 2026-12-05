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
ENTITY = "transaction"
ENTITY_PLURAL = "transactions"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = ENTITY_PLURAL

# Auth Configuration
# Public self-registration is disabled; use an existing admin/superadmin account.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# These will be dynamically replaced with real IDs in the Postman collection
CREATE_BODY_SUCCESS = {
    "player_id": "{{player_id}}",
    "transaction_type": 1,
    "payment_method": "transfer",
    "amount": 50000,
    "notes": "Registration fee payment",
    "transacted_at": "2026-06-01"
}

CREATE_BODY_BAD_REQUEST = {
    "player_id": "{{player_id}}",
    "transaction_type": 1,
    "payment_method": "transfer",
    "amount": 0,  # Zero amount to trigger TRANSACTION_AMOUNT_ZERO
    "transacted_at": "2026-06-01"
}

UPDATE_BODY = {
    "payment_method": "cash",
    "amount": 55000,
    "notes": "Updated payment"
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


def require_null_running_balance(response, label):
    """Require create/update transaction responses to serialize running_balance as null."""
    data = response.get("data") if isinstance(response, dict) else None
    if not isinstance(data, dict) or "running_balance" not in data or data["running_balance"] is not None:
        print(f"❌ Expected {label} response data.running_balance to be null. Response: {response}")
        exit(1)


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

operator_user_id = fetch_operator_user_id(BASE_URL, token)
print("✔ Operator identity loaded for example redaction (identifier not printed).")

# Create a tournament for smoke test
print("🧪 Creating a tournament for smoke test...")
tournament_create_body = {
    "name": "Test Tournament for Transactions",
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

# Create a community
print("🧪 Creating a community for smoke test...")
status_comm, comm_res = make_http_call("POST", f"/tournaments/{tournament_id}/communities", token, {"name": "Test Community"})
if status_comm != 200:
    print(f"❌ Failed to create community. Expected 200, got {status_comm}. Response: {comm_res}")
    exit(1)
community_id = comm_res.get("data", {}).get("id") if isinstance(comm_res, dict) else None
if not community_id:
    print("❌ Could not extract community_id from response")
    exit(1)
print(f"✔ Community created with ID: {community_id}")

# Create a player for the transaction
print("🧪 Creating a player for smoke test...")
status_player, player_res = make_http_call("POST", f"/tournaments/{tournament_id}/players", token, {
    "community_id": community_id,
    "name": "Test Player",
    "phone": "+6281234567890"
})
if status_player != 200:
    print(f"❌ Failed to create player. Expected 200, got {status_player}. Response: {player_res}")
    exit(1)
player_id = player_res.get("data", {}).get("id") if isinstance(player_res, dict) else None
if not player_id:
    print("❌ Could not extract player_id from response")
    exit(1)
print(f"✔ Player created with ID: {player_id}")

# Use real IDs for transaction tests
CREATE_BODY_SUCCESS_TEST = {
    "player_id": player_id,
    "transaction_type": 1,
    "payment_method": "transfer",
    "amount": 50000,
    "notes": "Registration fee payment",
    "transacted_at": "2026-06-01"
}

CREATE_BODY_BAD_REQUEST_TEST = {
    "player_id": player_id,
    "transaction_type": 1,
    "payment_method": "transfer",
    "amount": 0,  # Zero amount to trigger TRANSACTION_AMOUNT_ZERO
    "transacted_at": "2026-06-01"
}

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Success)...")
status_create, example_single = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}", token, CREATE_BODY_SUCCESS_TEST)
if status_create != 200:
    print(f"❌ Expected 200, got {status_create}. Response: {example_single}")
    exit(1)
require_null_running_balance(example_single, "create")
transaction_id = example_single.get("data", {}).get("id") if isinstance(example_single, dict) else None
if not transaction_id:
    print(f"❌ Could not extract transaction_id from create response: {example_single}")
    exit(1)
print(f"✔ Transaction created. ID: {transaction_id}")

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (Bad Request - zero amount)...")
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

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (filter by player_id)...")
status_200, example_list_player = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&player_id={player_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_player}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (filter by transaction_type)...")
status_200, example_list_type = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&transaction_type=1", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_type}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Get by ID)...")
status_200, example_get = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{transaction_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_get}")
    exit(1)

print(f"🧪 Testing PUT /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Update)...")
status_200, example_update = make_http_call("PUT", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{transaction_id}", token, {
    "payment_method": "cash",
    "amount": 55000,
    "notes": "Updated payment"
})
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_update}")
    exit(1)
require_null_running_balance(example_update, "update")

print(f"🧪 Testing DELETE /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}} (Delete)...")
status_delete, example_delete = make_http_call("DELETE", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{transaction_id}", token)
if status_delete != 200:
    print(f"❌ Expected 200, got {status_delete}. Response: {example_delete}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{{tournament_id}}/{ENTITY_PLURAL} (with include_deleted)...")
status_200, example_list_deleted = make_http_call("GET", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}?page=1&page_size=10&include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_deleted}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{{tournament_id}}/{ENTITY_PLURAL}/{{id}}/restore (Restore)...")
status_restore, example_restore = make_http_call("POST", f"/tournaments/{tournament_id}/{ENTITY_PLURAL}/{transaction_id}/restore", token)
if status_restore != 200:
    print(f"❌ Expected 200, got {status_restore}. Response: {example_restore}")
    exit(1)

# Redact the operator account identifier from captured examples while preserving
# disposable transaction IDs and the truthful response shape.
example_single = redact_operator_identity(example_single, operator_user_id)
example_list = redact_operator_identity(example_list, operator_user_id)
example_list_player = redact_operator_identity(example_list_player, operator_user_id)
example_list_type = redact_operator_identity(example_list_type, operator_user_id)
example_get = redact_operator_identity(example_get, operator_user_id)
example_update = redact_operator_identity(example_update, operator_user_id)
example_delete = redact_operator_identity(example_delete, operator_user_id)
example_list_deleted = redact_operator_identity(example_list_deleted, operator_user_id)
example_restore = redact_operator_identity(example_restore, operator_user_id)

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually
example_404 = {"message": "Transaction not found", "error": {}}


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
    out_dir = os.path.join(os.path.dirname(__file__), "..", "postman")
    os.makedirs(out_dir, exist_ok=True)
    out_file = os.path.join(out_dir, "api_collection.json")

    if os.path.exists(out_file):
        with open(out_file, "r") as f:
            return json.load(f), out_file
    else:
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
                {"key": "player_id", "value": "", "type": "string"},
                {"key": f"{ENTITY}_id", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def find_or_create_folder(collection, folder_name):
    for item in collection["item"]:
        if item.get("name") == folder_name and "item" in item:
            return item

    new_folder = {
        "name": folder_name,
        "item": []
    }
    collection["item"].append(new_folder)
    return new_folder

def update_collection_timestamp(collection):
    collection["info"]["description"] = f"Auto-generated dynamically from live smoke tests.\nExamples are captured from disposable fixtures."

def update_collection_variables(collection):
    existing_keys = {v["key"] for v in collection.get("variable", [])}
    required_vars = [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string"},
        {"key": "tournament_id", "value": "", "type": "string"},
        {"key": "player_id", "value": "", "type": "string"},
        {"key": f"{ENTITY}_id", "value": "", "type": "string"}
    ]

    if "variable" not in collection:
        collection["variable"] = []

    for var in required_vars:
        if var["key"] not in existing_keys:
            collection["variable"].append(var)

def build_id_extraction_script(entity, source="list"):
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

# Build Postman request objects
BASE_PATH = f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}"
ITEM_PATH = f"{BASE_PATH}/{{{{{ENTITY}_id}}}}"

list_req_default = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10"})
list_req_player = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "player_id": "{{player_id}}"})
list_req_type = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "transaction_type": "1"})
list_req_deleted = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "include_deleted": "true"})
create_req = build_pm_request("POST", BASE_PATH, CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", BASE_PATH, CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", ITEM_PATH)
update_req = build_pm_request("PUT", ITEM_PATH, UPDATE_BODY)
delete_req = build_pm_request("DELETE", ITEM_PATH)
restore_req = build_pm_request("POST", f"{ITEM_PATH}/restore")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
update_collection_variables(collection)
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default)", list_req_default, [
        pm_response("200 OK", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Filter by Player)", list_req_player, [
        pm_response("200 OK", "OK", 200, example_list_player, list_req_player),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Filter by Type)", list_req_type, [
        pm_response("200 OK", "OK", 200, example_list_type, list_req_type),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Include Deleted)", list_req_deleted, [
        pm_response("200 OK", "OK", 200, example_list_deleted, list_req_deleted),
    ]),
    pm_item(f"Create {ENTITY.capitalize()}", create_req, [
        pm_response("200 OK", "OK", 200, example_single, create_req),
        pm_response("400 Bad Request — Zero Amount", "Bad Request", 400, example_400, create_bad_req),
    ], event=[build_id_extraction_script(ENTITY, source="create")]),
    pm_item(f"Get {ENTITY.capitalize()} by ID", get_req, [
        pm_response("200 OK", "OK", 200, example_get, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item(f"Update {ENTITY.capitalize()}", update_req, [
        pm_response("200 OK", "OK", 200, example_update, update_req),
    ]),
    pm_item(f"Delete {ENTITY.capitalize()}", delete_req, [
        pm_response("200 OK", "OK", 200, example_delete, delete_req),
    ]),
    pm_item(f"Restore {ENTITY.capitalize()}", restore_req, [
        pm_response("200 OK", "OK", 200, example_restore, restore_req),
    ]),
]

# Update collection timestamp
update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)

    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
