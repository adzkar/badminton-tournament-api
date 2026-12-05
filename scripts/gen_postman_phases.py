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

from postman_smoke_fixture import FixtureError, create_tournament

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "phase"
ENTITY_PLURAL = "phases"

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
# First, we need to get a tournament_id for the tests
# We'll use the list tournaments endpoint to get one
TOURNAMENT_ID = None  # Will be set during smoke test

CREATE_BODY_SUCCESS = {
    "phase_type": "group",
    "name": "Group Stage",
    "sequence": 1
}

CREATE_BODY_BAD_REQUEST = {
    "phase_type": "invalid_type",  # Invalid phase_type to trigger 400
    "name": "Test",
    "sequence": 1
}

UPDATE_BODY = {
    "phase_type": "playoff",
    "name": "Playoff Round",
    "sequence": 2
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


def response_items(response):
    """Return the item array from a standard success-list response."""
    if not isinstance(response, dict):
        return []
    data = response.get("data")
    if not isinstance(data, dict):
        return []
    items = data.get("items")
    return items if isinstance(items, list) else []


def available_sequences(items, count=2):
    """Find up to `count` unused live sequence numbers for a smoke-test resource."""
    used = {
        item.get("sequence")
        for item in items
        if isinstance(item, dict) and isinstance(item.get("sequence"), int)
    }
    sequences = []
    for candidate in range(1, 32768):
        if candidate not in used:
            sequences.append(candidate)
            if len(sequences) >= count:
                break
    return sequences


def fetch_active_phase_items(tournament_id, token):
    """Fetch all active phases for sequence selection, transparently paginating."""
    items = []
    page = 1
    while True:
        status, response = make_http_call(
            "GET",
            f"/tournaments/{tournament_id}/phases?page={page}&page_size=100",
            token,
        )
        if status != 200:
            print(f"❌ Expected 200 while checking existing phases, got {status}. Response: {response}")
            exit(1)

        page_items = response_items(response)
        items.extend(page_items)
        data = response.get("data", {}) if isinstance(response, dict) else {}
        total = data.get("total", 0)
        if not page_items or len(items) >= total:
            return items
        page += 1


# ==============================================================================
# 3. SMOKE TEST RUNNER
# ==============================================================================
# These unprefixed endpoints are the protected administrative API. They require
# an admin or superadmin actor with access to the effective tournament.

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

    # Adjust this key based on your actual login response structure (e.g., auth_res["data"]["token"])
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

# === CUSTOMIZE YOUR TESTS BELOW ===
# Create a disposable tournament for this smoke test. Phase mutations must
# never target an arbitrary pre-existing operator tournament.
print("🧪 Creating a disposable tournament for phase smoke tests...")
try:
    TOURNAMENT_ID = create_tournament(BASE_URL, token, "Phases Smoke")
except FixtureError as error:
    print(f"❌ Failed to create disposable tournament: {error}")
    exit(1)
print(f"✔ Using smoke-test tournament_id: {TOURNAMENT_ID}")

# Choose currently unused sequence numbers so the live create/update calls do not
# conflict with phases already present in the selected tournament.
existing_phase_items = fetch_active_phase_items(TOURNAMENT_ID, token)
sequences = available_sequences(existing_phase_items, count=2)
if not sequences:
    print("❌ No available phase sequence remains in the selected tournament.")
    exit(1)
create_sequence = sequences[0]
update_sequence = sequences[1] if len(sequences) > 1 else sequences[0]
CREATE_BODY_SUCCESS_TEST = {**CREATE_BODY_SUCCESS, "sequence": create_sequence}
UPDATE_BODY_TEST = {**UPDATE_BODY, "sequence": update_sequence}

print(f"🧪 Testing POST /tournaments/{TOURNAMENT_ID}/phases (Success)...")
status_create, example_single = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/phases", token, CREATE_BODY_SUCCESS_TEST)
if status_create != 200:
    print(f"❌ Expected 200, got {status_create}. Response: {example_single}")
    exit(1)
phase_id = example_single.get("data", {}).get("id") if isinstance(example_single, dict) else None
if not phase_id:
    print(f"❌ Could not extract phase_id from create response: {example_single}")
    exit(1)
print(f"✔ Phase created. ID: {phase_id}")

print(f"🧪 Testing POST /tournaments/{TOURNAMENT_ID}/phases (Bad Request)...")
status_400, example_400 = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/phases", token, CREATE_BODY_BAD_REQUEST)
if status_400 != 400:
    print(f"❌ Expected 400, got {status_400}. Response: {example_400}")
    exit(1)
require_error_envelope(example_400, "create bad-request")

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/phases (default pagination)...")
status_200, example_list = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/phases?page=1&page_size=10", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/phases (with search)...")
status_200, example_list_search = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/phases?page=1&page_size=10&search=group", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_search}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/phases/{phase_id} (Get by ID)...")
status_200, example_get = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/phases/{phase_id}", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_get}")
    exit(1)

print(f"🧪 Testing PUT /tournaments/{TOURNAMENT_ID}/phases/{phase_id} (Update)...")
status_200, example_update = make_http_call("PUT", f"/tournaments/{TOURNAMENT_ID}/phases/{phase_id}", token, UPDATE_BODY_TEST)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_update}")
    exit(1)

print(f"🧪 Testing DELETE /tournaments/{TOURNAMENT_ID}/phases/{phase_id} (Delete)...")
status_delete, example_delete = make_http_call("DELETE", f"/tournaments/{TOURNAMENT_ID}/phases/{phase_id}", token)
if status_delete != 200:
    print(f"❌ Expected 200, got {status_delete}. Response: {example_delete}")
    exit(1)

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/phases (with include_deleted)...")
status_200, example_list_deleted = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/phases?page=1&page_size=10&include_deleted=true", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_list_deleted}")
    exit(1)

print(f"🧪 Testing POST /tournaments/{TOURNAMENT_ID}/phases/{phase_id}/restore (Restore)...")
status_restore, example_restore = make_http_call("POST", f"/tournaments/{TOURNAMENT_ID}/phases/{phase_id}/restore", token)
if status_restore != 200:
    print(f"❌ Expected 200, got {status_restore}. Response: {example_restore}")
    exit(1)
# === END CUSTOM TESTS ===

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 404 manually to avoid creating/deleting unnecessary data during the run
example_404 = {
    "message": f"Phase not found: {NOT_FOUND_EXAMPLE_ID}",
    "error": {}
}


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================
# The generated requests use the unprefixed protected admin/superadmin
# tournament-scoped API; they are not part of the `/public` surface.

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
                {"key": f"{ENTITY}_id", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def update_collection_variables(collection):
    """Ensure the collection has all variables used by this resource folder."""
    existing_keys = {v["key"] for v in collection.get("variable", [])}
    required_vars = [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string"},
        {"key": "tournament_id", "value": "", "type": "string"},
        {"key": f"{ENTITY}_id", "value": "", "type": "string"}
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

# === CUSTOMIZE YOUR COLLECTION ITEMS BELOW ===
# For phases, paths include tournament_id
# Use {{tournament_id}} variable for tournament_id
list_req_default = build_pm_request("GET", "/tournaments/{{tournament_id}}/phases", query_params={"page": "1", "page_size": "10"})
list_req_search = build_pm_request("GET", "/tournaments/{{tournament_id}}/phases", query_params={"page": "1", "page_size": "10", "search": "group"})
list_req_deleted = build_pm_request("GET", "/tournaments/{{tournament_id}}/phases", query_params={"page": "1", "page_size": "10", "include_deleted": "true"})
create_req = build_pm_request("POST", "/tournaments/{{tournament_id}}/phases", CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", "/tournaments/{{tournament_id}}/phases", CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", "/tournaments/{{tournament_id}}/phases/{{phase_id}}")
update_req = build_pm_request("PUT", "/tournaments/{{tournament_id}}/phases/{{phase_id}}", UPDATE_BODY)
delete_req = build_pm_request("DELETE", "/tournaments/{{tournament_id}}/phases/{{phase_id}}")
restore_req = build_pm_request("POST", "/tournaments/{{tournament_id}}/phases/{{phase_id}}/restore")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
update_collection_variables(collection)
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default)", list_req_default, [
        pm_response("200 OK", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (With Search)", list_req_search, [
        pm_response("200 OK", "OK", 200, example_list_search, list_req_search),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Include Deleted)", list_req_deleted, [
        pm_response("200 OK", "OK", 200, example_list_deleted, list_req_deleted),
    ]),
    pm_item(f"Create {ENTITY.capitalize()}", create_req, [
        pm_response("200 OK", "OK", 200, example_single, create_req),
        pm_response("400 Bad Request", "Bad Request", 400, example_400, create_bad_req),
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
# === END CUSTOM COLLECTION ITEMS ===

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)

    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
