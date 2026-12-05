#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for the public viewer/QR surface.
Performs a live smoke test against the API to capture real responses,
then appends to a single Postman v2.1 compatible JSON collection with folder structure.

Covers the intentionally unauthenticated endpoint inventory documented in
docs/features/PUBLIC_API_ENDPOINTS.md and docs/endpoint_policy_matrix.md:

- GET  /public/tournaments/{tournament_id}
- GET  /public/tournaments/{tournament_id}/communities
- GET  /public/tournaments/{tournament_id}/courts
- GET  /public/tournaments/{tournament_id}/players
- GET  /public/tournaments/{tournament_id}/player-pairs
- GET  /public/tournaments/{tournament_id}/groups
- GET  /public/tournaments/{tournament_id}/phases
- GET  /public/phases/{phase_id}/rounds
- GET  /public/tournaments/{tournament_id}/matches
- GET  /public/tournaments/{tournament_id}/matches/{id}
- GET  /public/tournaments/{tournament_id}/groups/{group_id}/standings
- GET  /public/tournaments/{tournament_id}/groups/standings
- GET  /public/tournaments/{tournament_id}/second-place-rankings
- GET  /public/tournaments/{tournament_id}/player-registrations/{player_id}
- POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register

A protected admin login is used only to create a fresh disposable fixture with
communities, courts, players, pairs, groups, phases, rounds, matches, standings,
and rankings. Every public example request itself is sent without an
Authorization header, and the generated Postman requests carry no Authorization
header either.

Truthfulness policy: response examples are attached only when captured live
from that disposable fixture; no fabricated rich examples are generated.

All successful reads, mutations, and actions return HTTP 200 (never 201/204).
Error responses use the envelope {"message": "...", "error": {}}.
"""

import os
import json
import urllib.request
import urllib.error

from postman_smoke_fixture import FixtureError, create_rich_tournament_fixture

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "public"
ENTITY_PLURAL = "public"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = "public"

# Auth Configuration.
# The login is used exclusively for protected disposable-fixture setup. It is
# never attached to the public example requests themselves.
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}


# device_info is optional on the QR mutation and limited to 512 bytes. The
# public registration response never echoes it back and public success examples
# must not contain it, so the QR mutation is captured and documented with an
# empty body.

# One byte over the documented 512-byte limit; always rejected with 400 before
# any registration state is inspected or mutated.
OVERSIZE_DEVICE_INFO_BODY = {
    "device_info": "x" * 513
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
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected fixture setup.")
elif USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH} (protected admin setup only)...")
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
    print("✔ Token acquired (used only for disposable fixture setup, never for public requests).")

# --- Disposable rich fixture setup --------------------------------------------
# Public examples are only useful when the tournament has communities, courts,
# players, pairs, groups, phases, rounds, matches, standings, and rankings. Build
# those rows in a fresh tournament so the QR mutation never touches operator data.

print("🧪 Creating a disposable rich tournament fixture for public smoke tests...")
try:
    fixture = create_rich_tournament_fixture(
        BASE_URL,
        token,
        "Public Smoke",
        complete_match=True,
        include_knockout=True,
    )
except FixtureError as error:
    print(f"❌ Failed to create disposable public fixture: {error}")
    exit(1)

TOURNAMENT_ID = fixture["tournament_id"]
PLAYER_ID = fixture["player_id"]
PHASE_ID = fixture["phase_id"]
MATCH_ID = fixture["match_id"]
GROUP_ID = fixture["group_id"]

# Generate rankings only inside the disposable fixture so the public ranking
# list has meaningful truthful content. This is protected setup, not a public request.
print("🧪 Generating second-place rankings inside the disposable fixture (protected setup)...")
status, generated = make_http_call(
    "POST", f"/tournaments/{TOURNAMENT_ID}/second-place-rankings/generate", token=token
)
if status != 200:
    print(f"❌ Expected 200 during fixture ranking generation, got {status}. Response: {generated}")
    exit(1)

print(f"✔ Using tournament_id: {TOURNAMENT_ID}")

# --- Public reads (never authenticated) ---------------------------------------
# Each capture is a (status, body) tuple. Examples are only attached when the
# endpoint was actually reachable; empty arrays are valid truthful captures.

def capture_public_get(label, path):
    print(f"🧪 Testing GET {path} (Public, {label})...")
    capture = make_http_call("GET", path)
    if capture[0] != 200:
        print(f"⚠️ Expected 200, got {capture[0]}. Response: {capture[1]}")
    return capture

cap_tournament = capture_public_get(
    "tournament detail", f"/public/tournaments/{TOURNAMENT_ID}"
)
cap_communities = capture_public_get(
    "communities", f"/public/tournaments/{TOURNAMENT_ID}/communities"
)
cap_courts = capture_public_get(
    "courts", f"/public/tournaments/{TOURNAMENT_ID}/courts"
)
cap_players = capture_public_get(
    "players", f"/public/tournaments/{TOURNAMENT_ID}/players"
)
cap_player_pairs = capture_public_get(
    "player pairs", f"/public/tournaments/{TOURNAMENT_ID}/player-pairs"
)
cap_groups = capture_public_get(
    "groups", f"/public/tournaments/{TOURNAMENT_ID}/groups"
)
cap_phases = capture_public_get(
    "phases", f"/public/tournaments/{TOURNAMENT_ID}/phases"
)
cap_matches = capture_public_get(
    "matches", f"/public/tournaments/{TOURNAMENT_ID}/matches"
)
cap_all_standings = capture_public_get(
    "all group standings", f"/public/tournaments/{TOURNAMENT_ID}/groups/standings"
)
cap_second_place = capture_public_get(
    "second place rankings", f"/public/tournaments/{TOURNAMENT_ID}/second-place-rankings"
)

# --- Dependent fixture IDs supplied by the disposable rich fixture -------------

print(f"✔ Using player_id: {PLAYER_ID}")
print(f"✔ Using phase_id: {PHASE_ID}")
print(f"✔ Using match_id: {MATCH_ID}")
print(f"✔ Using group_id: {GROUP_ID}")

cap_rounds = capture_public_get(
    "rounds", f"/public/phases/{PHASE_ID}/rounds"
)
cap_match_detail = capture_public_get(
    "match detail", f"/public/tournaments/{TOURNAMENT_ID}/matches/{MATCH_ID}"
)
cap_group_standings = capture_public_get(
    "group standings", f"/public/tournaments/{TOURNAMENT_ID}/groups/{GROUP_ID}/standings"
)
cap_qr_detail = capture_public_get(
    "QR player detail", f"/public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}"
)

# --- Public QR registration mutation (never authenticated) --------------------
# The oversize device_info probe is rejected with 400 before any registration
# state is inspected, so it is safe to run before the real registration.

print(f"🧪 Testing POST /public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register with oversize device_info (expect 400)...")
cap_qr_oversize = make_http_call(
    "POST",
    f"/public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register",
    body=OVERSIZE_DEVICE_INFO_BODY,
)
if cap_qr_oversize[0] != 400:
    print(f"❌ Expected 400, got {cap_qr_oversize[0]}. Response: {cap_qr_oversize[1]}")
    exit(1)

print(f"🧪 Testing POST /public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register (Public QR mutation)...")
cap_qr_register = make_http_call(
    "POST",
    f"/public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register",
)
if cap_qr_register[0] != 200:
    print(f"❌ Expected 200, got {cap_qr_register[0]}. Response: {cap_qr_register[1]}")
    exit(1)

print(f"🧪 Repeating public QR registration (expect 409 duplicate capture)...")
cap_qr_duplicate = make_http_call(
    "POST",
    f"/public/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register",
)
if cap_qr_duplicate[0] != 409:
    print(f"❌ Expected 409, got {cap_qr_duplicate[0]}. Response: {cap_qr_duplicate[1]}")
    exit(1)

# Remove only the registration row this run created. The fixture player is
# disposable and was unregistered before this smoke test.
print(f"🧹 Cleaning up the registration created during this run (protected)...")
status, cleanup_response = make_http_call(
    "DELETE",
    f"/tournaments/{TOURNAMENT_ID}/player-registrations/{PLAYER_ID}/register",
    token=token,
)
if status != 200:
    print(f"❌ Expected 200 during registration cleanup, got {status}. Response: {cleanup_response}")
    exit(1)

print("✅ Smoke tests finished. Real data captured successfully.")

# Static reference error examples using the canonical {"message": "...", "error": {}}
# envelope. Live captures are preferred wherever the smoke test produced them.
example_404_tournament = {"message": f"Tournament not found: {TOURNAMENT_ID}", "error": {}}
example_404_player = {"message": f"Player not found: {PLAYER_ID}", "error": {}}
example_400_device_info = {"message": "device_info must be at most 512 bytes", "error": {}}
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
                {"key": "player_id", "value": "", "type": "string"},
                {"key": "phase_id", "value": "", "type": "string"},
                {"key": "match_id", "value": "", "type": "string"},
                {"key": "group_id", "value": "", "type": "string"}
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

    Successful reads are always HTTP 200 in this API, so the extraction trigger
    intentionally matches exactly 200 and nothing else.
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
# Every request in this folder is intentionally unauthenticated: no
# Authorization header is ever attached, matching the /public policy surface.

LIST_QUERY = {"page": "1", "page_size": "10"}

tournament_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}", auth_required=False
)
communities_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/communities", auth_required=False, query_params=dict(LIST_QUERY)
)
courts_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/courts", auth_required=False, query_params=dict(LIST_QUERY)
)
players_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/players", auth_required=False, query_params=dict(LIST_QUERY)
)
player_pairs_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/player-pairs", auth_required=False, query_params=dict(LIST_QUERY)
)
groups_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/groups", auth_required=False, query_params=dict(LIST_QUERY)
)
phases_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/phases", auth_required=False, query_params=dict(LIST_QUERY)
)
rounds_req = build_pm_request(
    "GET", "/public/phases/{{phase_id}}/rounds", auth_required=False, query_params=dict(LIST_QUERY)
)
matches_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/matches", auth_required=False, query_params=dict(LIST_QUERY)
)
match_detail_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/matches/{{match_id}}", auth_required=False
)
group_standings_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/groups/{{group_id}}/standings", auth_required=False
)
all_standings_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/groups/standings", auth_required=False
)
second_place_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/second-place-rankings", auth_required=False
)
qr_detail_req = build_pm_request(
    "GET", "/public/tournaments/{{tournament_id}}/player-registrations/{{player_id}}", auth_required=False
)
# The public QR mutation is documented with no body: device_info is optional and
# must not appear in public success examples. The oversize variant below exists
# only as the originalRequest of the 400 rejection example.
qr_register_req = build_pm_request(
    "POST",
    "/public/tournaments/{{tournament_id}}/player-registrations/{{player_id}}/register",
    auth_required=False,
)
qr_register_oversize_req = build_pm_request(
    "POST",
    "/public/tournaments/{{tournament_id}}/player-registrations/{{player_id}}/register",
    body=OVERSIZE_DEVICE_INFO_BODY,
    auth_required=False,
)

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
ensure_collection_variables(collection, ["tournament_id", "player_id", "phase_id", "match_id", "group_id"])
folder = find_or_create_folder(collection, FOLDER_NAME)

# --- Assemble truthfully labeled example responses per request ----------------
# Only real captures from the disposable rich fixture are attached; no
# fabricated success examples are generated.

def captured_list(capture, request, extra=None):
    responses = []
    captured = captured_example(capture, request)
    if captured:
        responses.append(captured)
    for example in (extra or []):
        responses.append(example)
    return responses

tournament_responses = captured_list(cap_tournament, tournament_req, [
    pm_response("404 Not Found", "Not Found", 404, example_404_tournament, tournament_req),
] if cap_tournament and cap_tournament[0] != 404 else [])

qr_detail_responses = []
captured = captured_example(cap_qr_detail, qr_detail_req)
if captured:
    qr_detail_responses.append(captured)
if cap_qr_detail and cap_qr_detail[0] not in (404,):
    qr_detail_responses.append(pm_response("404 Not Found", "Not Found", 404, example_404_player, qr_detail_req))

qr_register_responses = []
captured = captured_example(cap_qr_register, qr_register_req)
if captured:
    qr_register_responses.append(captured)
captured = captured_example(cap_qr_oversize, qr_register_oversize_req)
if captured:
    qr_register_responses.append(captured)
captured = captured_example(cap_qr_duplicate, qr_register_req)
if captured:
    qr_register_responses.append(captured)

# Add items to folder
folder["item"] = [
    pm_item("Get Tournament Detail (Public)", tournament_req, tournament_responses),
    pm_item("List Communities (Public)", communities_req, captured_list(cap_communities, communities_req)),
    pm_item("List Courts (Public)", courts_req, captured_list(cap_courts, courts_req)),
    pm_item("List Players (Public)", players_req, captured_list(cap_players, players_req),
            event=[build_id_extraction_script("player", "list")]),
    pm_item("List Player Pairs (Public)", player_pairs_req, captured_list(cap_player_pairs, player_pairs_req)),
    pm_item("List Groups (Public)", groups_req, captured_list(cap_groups, groups_req),
            event=[build_id_extraction_script("group", "list")]),
    pm_item("List Phases (Public)", phases_req, captured_list(cap_phases, phases_req),
            event=[build_id_extraction_script("phase", "list")]),
    pm_item("List Rounds (Public)", rounds_req, captured_list(cap_rounds, rounds_req)),
    pm_item("List Matches (Public)", matches_req, captured_list(cap_matches, matches_req),
            event=[build_id_extraction_script("match", "list")]),
    pm_item("Get Match Detail (Public)", match_detail_req, captured_list(cap_match_detail, match_detail_req)),
    pm_item("Get Group Standings (Public)", group_standings_req, captured_list(cap_group_standings, group_standings_req)),
    pm_item("Get All Group Standings (Public)", all_standings_req, captured_list(cap_all_standings, all_standings_req)),
    pm_item("Get Second Place Rankings (Public)", second_place_req, captured_list(cap_second_place, second_place_req)),
    pm_item("Get QR Player Detail (Public)", qr_detail_req, qr_detail_responses),
    pm_item("Register Player via QR (Public)", qr_register_req, qr_register_responses),
]

# Update collection timestamp
update_collection_timestamp(collection)
# === END CUSTOM COLLECTION ITEMS ===

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)

    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
