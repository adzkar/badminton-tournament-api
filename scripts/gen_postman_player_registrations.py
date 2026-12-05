#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for player registrations.
Performs a live smoke test against the API to capture real responses,
then appends to a single Postman v2.1 compatible JSON collection with folder structure.

Endpoint inventory (see docs/endpoint_policy_matrix.md and docs/features/PUBLIC_API_ENDPOINTS.md):
- GET  /tournaments/{tournament_id}/player-registrations                             (protected staff list)
- GET  /tournaments/{tournament_id}/player-registrations/{player_id}                 (protected staff detail)
- POST /tournaments/{tournament_id}/player-registrations/{player_id}/register        (protected staff mutation)
- DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register      (protected staff deletion)
- GET  /tournaments/{tournament_id}/player-registrations/summary                     (protected summary)

The minimized public QR detail/mutation pair is intentionally covered once in
gen_postman_public.py rather than duplicated in this protected staff folder.

All successful reads, mutations, and actions return HTTP 200 (never 201/204).
Error responses use the envelope {"message": "...", "error": {}}.
"""

import os
import json
import urllib.request
import urllib.error

from postman_smoke_fixture import FixtureError, create_base_tournament_fixture

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "player_registration"
ENTITY_PLURAL = "player_registrations"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = "player_registrations"

# Auth Configuration.
# Public self-registration via /auth/register is disabled API-wide, so protected
# setup relies exclusively on a pre-provisioned login account.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}


# device_info is optional on the protected staff registration endpoint, limited
# to 512 bytes, and echoed in the staff response. The public QR variants and
# their minimized examples are covered by gen_postman_public.py.
STAFF_REGISTER_BODY = {
    "device_info": "postman-smoke-test-device"
}

STATUS_LABELS = {
    200: "OK",
    400: "Bad Request",
    401: "Unauthorized",
    403: "Forbidden",
    404: "Not Found",
    409: "Conflict",
    429: "Too Many Requests",
    500: "Internal Server Error",
    503: "Service Unavailable",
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
    if body is not None:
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
    except urllib.error.URLError as e:
        print(f"❌ Could not connect to {BASE_URL}: {e}")
        exit(1)

# ==============================================================================
# 3. SMOKE TEST RUNNER
# ==============================================================================

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = os.environ.get("TEST_AUTH_TOKEN")
if token:
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected smoke-test setup.")
elif USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status != 200:
        print(f"❌ Login failed! Status: {status}, Response: {auth_res}")
        print("   Set TEST_LOGIN_EMAIL/TEST_LOGIN_PASSWORD for a pre-provisioned account.")
        exit(1)

    token = auth_res.get("token") or auth_res.get("access_token")
    if not token and isinstance(auth_res, dict) and isinstance(auth_res.get("data"), dict):
        token = auth_res["data"].get("token") or auth_res["data"].get("access_token")
    if not token:
        print("❌ Could not extract token from login response!")
        print(f"Available keys: {auth_res.keys() if isinstance(auth_res, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

# --- Disposable fixture setup -------------------------------------------------
# Create a fresh tournament and player for this script. Registration mutations
# must never target or pre-clean rows in an arbitrary operator tournament.

print("🧪 Creating a disposable tournament/player fixture for registration smoke tests...")
try:
    fixture = create_base_tournament_fixture(BASE_URL, token, "Registration Smoke")
except FixtureError as error:
    print(f"❌ Failed to create disposable registration fixture: {error}")
    exit(1)
TOURNAMENT_ID = fixture["tournament_id"]
PLAYER_ID = fixture["player_id"]
print(f"✔ Using tournament_id: {TOURNAMENT_ID}")
print(f"✔ Using player_id: {PLAYER_ID}")

# --- Protected staff endpoints -----------------------------------------------

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/player-registrations (Protected)...")
cap_list = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/player-registrations", token=token)
if cap_list[0] != 200:
    print(f"⚠️ Expected 200, got {cap_list[0]}. Response: {cap_list[1]}")

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/player-registrations without token (expect 401)...")
cap_list_unauthenticated = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/player-registrations")
if cap_list_unauthenticated[0] != 401:
    print(f"⚠️ Expected 401, got {cap_list_unauthenticated[0]}. Response: {cap_list_unauthenticated[1]}")

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID} (Protected staff detail)...")
cap_staff_detail = make_http_call(
    "GET", f"/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}", token=token
)
if cap_staff_detail[0] != 200:
    print(f"⚠️ Expected 200, got {cap_staff_detail[0]}. Response: {cap_staff_detail[1]}")

print(f"🧪 Testing GET /tournaments/{TOURNAMENT_ID}/player-registrations/summary (Protected)...")
cap_summary = make_http_call("GET", f"/tournaments/{TOURNAMENT_ID}/player-registrations/summary", token=token)
if cap_summary[0] != 200:
    print(f"⚠️ Expected 200, got {cap_summary[0]}. Response: {cap_summary[1]}")

print(f"🧪 Testing POST /tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register (Protected staff mutation)...")
cap_staff_register = make_http_call(
    "POST",
    f"/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register",
    token=token,
    body=STAFF_REGISTER_BODY,
)
if cap_staff_register[0] != 200:
    print(f"⚠️ Expected 200, got {cap_staff_register[0]}. Response: {cap_staff_register[1]}")

print(f"🧪 Testing DELETE /tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register (Protected)...")
cap_delete = make_http_call(
    "DELETE", f"/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register", token=token
)
if cap_delete[0] != 200:
    print(f"⚠️ Expected 200, got {cap_delete[0]}. Response: {cap_delete[1]}")

print("✅ Smoke tests finished. Real data captured successfully.")

# Static reference error examples using the canonical {"message": "...", "error": {}}
# envelope. Live captures are preferred wherever the smoke test produced them.
example_401 = {"message": "Unauthorized", "error": {}}
example_403 = {"message": "Forbidden", "error": {}}
example_404_player = {"message": f"Player not found: {PLAYER_ID}", "error": {}}
example_404_registration = {"message": f"Player registration not found: {PLAYER_ID}", "error": {}}
example_409_duplicate = {"message": "Player already registered for this tournament", "error": {}}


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

def captured_example(capture, request):
    """Build a truthfully labeled Postman example from a captured (status, body) tuple."""
    if capture is None:
        return None
    status, body = capture
    label = STATUS_LABELS.get(status, "Unexpected")
    return pm_response(f"{status} {label}", label, status, body, request)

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
                {"key": "player_id", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def ensure_collection_variables(collection, keys):
    """Append missing collection variables without disturbing existing values."""
    existing = {variable.get("key") for variable in collection.get("variable", [])}
    for key in keys:
        if key not in existing:
            collection.setdefault("variable", []).append({"key": key, "value": "", "type": "string"})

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

    Successful mutations and reads are always HTTP 200 in this API, so the
    extraction trigger intentionally matches exactly 200 and nothing else.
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

# === COLLECTION ITEMS ===
# Protected staff endpoints require admin/superadmin tournament access and send
# Bearer {{token}}. Public QR endpoints are intentionally represented only in the
# complete `public` folder generated by gen_postman_public.py.

list_registrations_req = build_pm_request(
    "GET",
    "/tournaments/{{tournament_id}}/player-registrations",
    auth_required=True,
    query_params={"page": "1", "page_size": "10"},
)
staff_detail_req = build_pm_request(
    "GET",
    "/tournaments/{{tournament_id}}/player-registrations/{{player_id}}",
    auth_required=True,
)
staff_register_req = build_pm_request(
    "POST",
    "/tournaments/{{tournament_id}}/player-registrations/{{player_id}}/register",
    body=STAFF_REGISTER_BODY,
    auth_required=True,
)
delete_registration_req = build_pm_request(
    "DELETE",
    "/tournaments/{{tournament_id}}/player-registrations/{{player_id}}/register",
    auth_required=True,
)
summary_req = build_pm_request(
    "GET",
    "/tournaments/{{tournament_id}}/player-registrations/summary",
    auth_required=True,
)

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
ensure_collection_variables(collection, ["tournament_id", "player_id"])
folder = find_or_create_folder(collection, FOLDER_NAME)

# --- Assemble truthfully labeled example responses per request ----------------

list_responses = []
captured = captured_example(cap_list, list_registrations_req)
if captured:
    list_responses.append(captured)
captured = captured_example(cap_list_unauthenticated, list_registrations_req)
if captured:
    list_responses.append(captured)
else:
    list_responses.append(pm_response("401 Unauthorized", "Unauthorized", 401, example_401, list_registrations_req))

staff_detail_responses = []
captured = captured_example(cap_staff_detail, staff_detail_req)
if captured:
    staff_detail_responses.append(captured)
staff_detail_responses.append(pm_response("401 Unauthorized", "Unauthorized", 401, example_401, staff_detail_req))
if not cap_staff_detail or cap_staff_detail[0] != 404:
    staff_detail_responses.append(pm_response("404 Not Found", "Not Found", 404, example_404_player, staff_detail_req))

staff_register_responses = []
captured = captured_example(cap_staff_register, staff_register_req)
if captured:
    staff_register_responses.append(captured)
staff_register_responses.append(pm_response("401 Unauthorized", "Unauthorized", 401, example_401, staff_register_req))
staff_register_responses.append(pm_response("403 Forbidden", "Forbidden", 403, example_403, staff_register_req))
if not cap_staff_register or cap_staff_register[0] != 409:
    staff_register_responses.append(pm_response("409 Conflict", "Conflict", 409, example_409_duplicate, staff_register_req))

delete_responses = []
captured = captured_example(cap_delete, delete_registration_req)
if captured:
    delete_responses.append(captured)
delete_responses.append(pm_response("401 Unauthorized", "Unauthorized", 401, example_401, delete_registration_req))
if not cap_delete or cap_delete[0] != 404:
    delete_responses.append(pm_response("404 Not Found", "Not Found", 404, example_404_registration, delete_registration_req))

summary_responses = []
captured = captured_example(cap_summary, summary_req)
if captured:
    summary_responses.append(captured)
summary_responses.append(pm_response("401 Unauthorized", "Unauthorized", 401, example_401, summary_req))
summary_responses.append(pm_response("403 Forbidden", "Forbidden", 403, example_403, summary_req))

# Add items to folder
folder["item"] = [
    # Protected staff endpoints (admin/superadmin tournament access)
    pm_item("List Tournament Player Registrations (Protected)", list_registrations_req, list_responses,
            event=[build_id_extraction_script("player", "list")]),
    pm_item("Get Player Registration for Staff (Protected)", staff_detail_req, staff_detail_responses),
    pm_item("Register Player as Staff (Protected)", staff_register_req, staff_register_responses),
    pm_item("Delete Player Registration (Protected)", delete_registration_req, delete_responses),
    pm_item("Get Registration Summary (Protected)", summary_req, summary_responses),
]

# Update collection timestamp
update_collection_timestamp(collection)
# === END CUSTOM COLLECTION ITEMS ===

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)

    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
