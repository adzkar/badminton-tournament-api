#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for administrative match endpoints.

The script performs a live smoke test in a fresh disposable tournament fixture.
It captures the real nested MatchDto read shape and the real flat MatchListDto
mutation shape, then updates the matches folder in postman/api_collection.json.

All match endpoints in this folder are protected administrative endpoints:
authentication plus the admin or superadmin role, tournament-scoped. Per
ADR-0005 every successful create/update/lifecycle action returns exactly
HTTP 200. Error responses use {"message": "...", "error": {}}.
"""

import os
import json
import uuid
import urllib.request
import urllib.error

from postman_smoke_fixture import (
    FixtureError,
    add_group_structure_fixture,
    create_base_tournament_fixture,
)

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")
ENTITY = "match"
ENTITY_PLURAL = "matches"
FOLDER_NAME = ENTITY_PLURAL

USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", ""),
}

# Collection request bodies use Postman variables. Live smoke-test bodies are
# built separately with real disposable fixture IDs.
CREATE_BODY_SUCCESS = {
    "round_id": "{{round_id}}",
    "points_to_win": 21,
}
CREATE_BODY_BAD_REQUEST = {
    "round_id": "{{round_id}}",
    "next_match_slot": "a",
    "points_to_win": 21,
}
UPDATE_BODY = {
    "court_id": "{{court_id}}",
    "scheduled_at": "2026-03-15T09:00:00Z",
    "points_to_win": 21,
}
MATCH_SEED_BODY = {
    "pair_a_id": "{{pair_a_id}}",
    "pair_b_id": "{{pair_b_id}}",
}
MATCH_COMPLETE_BODY = {
    "winner_id": "{{pair_a_id}}",
    "winner_score": 21,
    "loser_score": 15,
    "shuttles_used": 3,
}
MATCH_WALKOVER_BODY = {
    "winner_id": "{{pair_a_id}}",
    "walkover_reason": "Pair B did not show up at scheduled time",
}
MATCH_CORRECT_SCORE_BODY = {
    "winner_id": "{{pair_a_id}}",
    "winner_score": 21,
    "loser_score": 18,
    "shuttles_used": 4,
}

# ==============================================================================
# 2. API CLIENT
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
            response_body = response.read().decode()
            try:
                return response.status, json.loads(response_body) if response_body else None
            except json.JSONDecodeError:
                return response.status, response_body if response_body else None
    except urllib.error.HTTPError as error:
        response_body = error.read().decode()
        try:
            return error.code, json.loads(response_body) if response_body else None
        except json.JSONDecodeError:
            return error.code, response_body if response_body else None


def require_status(expected, status, response, label):
    if status != expected:
        print(f"❌ {label}: expected {expected}, got {status}. Response: {response}")
        exit(1)
    return response


# ==============================================================================
# 3. LIVE FIXTURE AND MATCH LIFECYCLE SMOKE TEST
# ==============================================================================

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = os.environ.get("TEST_AUTH_TOKEN")
if token:
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected smoke-test setup.")
elif USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_response = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status != 200:
        print(f"❌ Login failed! Expected 200, got {status}. Response: {auth_response}")
        exit(1)
    token = auth_response.get("data", {}).get("token") if isinstance(auth_response, dict) else None
    if not token:
        print("❌ Could not extract token from login response data.token!")
        print(f"Available keys: {auth_response.keys() if isinstance(auth_response, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

print("🧪 Creating a disposable tournament fixture for match smoke tests...")
try:
    fixture = create_base_tournament_fixture(BASE_URL, token, "Matches Smoke")
    add_group_structure_fixture(BASE_URL, token, fixture)
except FixtureError as error:
    print(f"❌ Failed to create disposable match fixture: {error}")
    exit(1)

tournament_id = fixture["tournament_id"]
round_id = fixture["round_id"]
court_id = fixture["court_id"]
pair_a_id = fixture["pair_a_id"]
pair_b_id = fixture["pair_b_id"]
player_a_id = fixture["player_ids"][0]
community_id = fixture["community_id"]
phase_id = fixture["phase_id"]
print(f"✔ Using smoke-test tournament_id: {tournament_id}")

base_path = f"/tournaments/{tournament_id}/matches"

# Create the shell used consistently by every mutation example.
print("🧪 Testing POST /tournaments/{tournament_id}/matches (Success)...")
live_create_body = {"round_id": round_id, "points_to_win": 21}
status, example_create = make_http_call("POST", base_path, token, live_create_body)
require_status(200, status, example_create, "create match")
match_id = example_create.get("data", {}).get("id") if isinstance(example_create, dict) else None
if not match_id:
    print(f"❌ Could not extract match id from create response: {example_create}")
    exit(1)
print(f"✔ Match created with ID: {match_id}")

print("🧪 Testing POST /tournaments/{tournament_id}/matches (Bad Request)...")
status, example_400 = make_http_call(
    "POST",
    base_path,
    token,
    {"round_id": round_id, "next_match_slot": "a", "points_to_win": 21},
)
require_status(400, status, example_400, "create match bad request")

print("🧪 Testing GET /tournaments/{tournament_id}/matches without token (expect 401)...")
status, example_401 = make_http_call("GET", base_path)
require_status(401, status, example_401, "unauthenticated match list")

item_path = f"{base_path}/{match_id}"

# Schedule the match before seeding; this is a mutable but lifecycle-neutral update.
print("🧪 Testing PATCH /tournaments/{tournament_id}/matches/{id} (Update schedule)...")
live_update_body = {
    "court_id": court_id,
    "scheduled_at": "2026-03-15T09:00:00Z",
    "points_to_win": 21,
}
status, example_update = make_http_call("PATCH", item_path, token, live_update_body)
require_status(200, status, example_update, "update match")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/seed (Seed both slots)...")
live_seed_body = {"pair_a_id": pair_a_id, "pair_b_id": pair_b_id}
status, example_seed = make_http_call("POST", f"{item_path}/seed", token, live_seed_body)
require_status(200, status, example_seed, "seed match")

# Capture list variants while the match is seeded and scheduled.
print("🧪 Testing administrative match list variants...")
list_queries = {
    "default": "",
    "phase": f"&phase_id={phase_id}",
    "round": f"&round_id={round_id}",
    "status": "&status=pending",
    "court": f"&court_id={court_id}",
    "pair": f"&pair_id={pair_a_id}",
    "player": f"&player_id={player_a_id}",
    "community": f"&community_id={community_id}",
    "date": "&date=2026-03-15",
}
example_lists = {}
for key, suffix in list_queries.items():
    status, response = make_http_call("GET", f"{base_path}?page=1&page_size=10{suffix}", token)
    require_status(200, status, response, f"list matches {key}")
    example_lists[key] = response
example_list = example_lists["default"]

# Exercise both unseed routes, then reseed so lifecycle tests can continue.
print("🧪 Testing DELETE /tournaments/{tournament_id}/matches/{id}/seed/a...")
status, example_unseed_a = make_http_call("DELETE", f"{item_path}/seed/a", token)
require_status(200, status, example_unseed_a, "unseed slot A")

print("🧪 Testing DELETE /tournaments/{tournament_id}/matches/{id}/seed/b...")
status, example_unseed_b = make_http_call("DELETE", f"{item_path}/seed/b", token)
require_status(200, status, example_unseed_b, "unseed slot B")

print("🧪 Re-seeding match for lifecycle tests...")
status, _ = make_http_call("POST", f"{item_path}/seed", token, live_seed_body)
require_status(200, status, _, "reseed match")

print("🧪 Testing correct-score before completion (expect 400)...")
live_correct_body = {
    "winner_id": pair_a_id,
    "winner_score": 21,
    "loser_score": 18,
    "shuttles_used": 4,
}
status, example_correct_score_400 = make_http_call("POST", f"{item_path}/correct-score", token, live_correct_body)
require_status(400, status, example_correct_score_400, "correct score before completion")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/start...")
status, example_start = make_http_call("POST", f"{item_path}/start", token)
require_status(200, status, example_start, "start match")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/complete...")
live_complete_body = {
    "winner_id": pair_a_id,
    "winner_score": 21,
    "loser_score": 15,
    "shuttles_used": 3,
}
status, example_complete = make_http_call("POST", f"{item_path}/complete", token, live_complete_body)
require_status(200, status, example_complete, "complete match")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/correct-score...")
status, example_correct_score = make_http_call("POST", f"{item_path}/correct-score", token, live_correct_body)
require_status(200, status, example_correct_score, "correct match score")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/reset...")
status, example_reset = make_http_call("POST", f"{item_path}/reset", token)
require_status(200, status, example_reset, "reset match")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/walkover...")
live_walkover_body = {
    "winner_id": pair_a_id,
    "walkover_reason": "Pair B did not show up at scheduled time",
}
status, example_walkover = make_http_call("POST", f"{item_path}/walkover", token, live_walkover_body)
require_status(200, status, example_walkover, "walkover match")

print("🧪 Testing POST /tournaments/{tournament_id}/matches/{id}/clear-schedule...")
status, example_clear_schedule = make_http_call("POST", f"{item_path}/clear-schedule", token)
require_status(200, status, example_clear_schedule, "clear match schedule")

print("🧪 Testing GET /tournaments/{tournament_id}/matches/{id} (detail)...")
status, example_get = make_http_call("GET", item_path, token)
require_status(200, status, example_get, "get match detail")

print("🧪 Testing GET /tournaments/{tournament_id}/matches/{id} (not found)...")
missing_id = str(uuid.uuid4())
status, example_404 = make_http_call("GET", f"{base_path}/{missing_id}", token)
require_status(404, status, example_404, "get missing match")

print("✅ Smoke tests passed. Real data captured successfully.")

# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================

def build_pm_request(method, path, body=None, auth_required=True, query_params=None, description=None):
    headers = [{"key": "Content-Type", "value": "application/json"}]
    if auth_required:
        headers.append({"key": "Authorization", "value": "Bearer {{token}}"})

    url_obj = {
        "raw": f"{{{{base_url}}}}{path}",
        "host": ["{{base_url}}"],
        "path": [part for part in path.split("/") if part],
    }
    if query_params:
        query_string = "&".join([f"{key}={value}" for key, value in query_params.items()])
        url_obj["raw"] = f"{{{{base_url}}}}{path}?{query_string}"
        url_obj["query"] = [{"key": key, "value": value} for key, value in query_params.items()]

    request = {"method": method, "header": headers, "url": url_obj}
    if body:
        request["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    if description:
        request["description"] = description
    return request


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
        "body": json.dumps(body, indent=2) if body else "",
    }


def load_or_create_collection():
    out_dir = os.path.join(os.path.dirname(__file__), "..", "postman")
    os.makedirs(out_dir, exist_ok=True)
    out_file = os.path.join(out_dir, "api_collection.json")
    if os.path.exists(out_file):
        with open(out_file, "r") as file:
            return json.load(file), out_file

    collection = {
        "info": {
            "name": "Badminton Tournament API",
            "description": f"Auto-generated dynamically from live smoke tests.\nExamples are captured from disposable fixtures.",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "variable": [
            {"key": "base_url", "value": BASE_URL, "type": "string"},
            {"key": "token", "value": "", "type": "string"},
        ],
        "item": [],
    }
    return collection, out_file


def ensure_collection_variables(collection, keys):
    existing = {variable.get("key") for variable in collection.get("variable", [])}
    for key in keys:
        if key not in existing:
            collection.setdefault("variable", []).append({"key": key, "value": "", "type": "string"})


def find_or_create_folder(collection, folder_name):
    for item in collection["item"]:
        if item.get("name") == folder_name and "item" in item:
            return item
    folder = {"name": folder_name, "item": []}
    collection["item"].append(folder)
    return folder


def update_collection_timestamp(collection):
    collection["info"]["description"] = (
        "Auto-generated dynamically from live smoke tests.\n"
        f"Examples are captured from disposable fixtures."
    )


def build_id_extraction_script(entity, source="list"):
    if source == "list":
        extraction_code = "var id = jsonData.data.items[0].id;"
    else:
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
                "        if (id) {",
                f"            pm.collectionVariables.set('{entity}_id', id);",
                f"            console.log('{entity}_id set successfully: ' + id);",
                "        }",
                "    } catch(e) {",
                "        console.log('Error extracting id: ' + e);",
                "    }",
                "}",
            ],
        },
    }


ADMIN_NOTE = "Protected: requires authentication and the admin or superadmin role (tournament-scoped)."
BASE_PATH = f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}"
ITEM_PATH = f"{BASE_PATH}/{{{{{ENTITY}_id}}}}"

list_req_default = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10"}, description=f"List matches with nested MatchDto items. {ADMIN_NOTE}")
list_req_phase = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "phase_id": "{{phase_id}}"}, description=f"List matches filtered by phase. {ADMIN_NOTE}")
list_req_round = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "round_id": "{{round_id}}"}, description=f"List matches filtered by round. {ADMIN_NOTE}")
list_req_status = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "status": "pending"}, description=f"List matches filtered by status. {ADMIN_NOTE}")
list_req_court = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "court_id": "{{court_id}}"}, description=f"List matches filtered by court. {ADMIN_NOTE}")
list_req_pair = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "pair_id": "{{pair_a_id}}"}, description=f"List matches involving a pair. {ADMIN_NOTE}")
list_req_player = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "player_id": "{{player_id}}"}, description=f"List matches involving a player. {ADMIN_NOTE}")
list_req_community = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "community_id": "{{community_id}}"}, description=f"List matches involving a community. {ADMIN_NOTE}")
list_req_date = build_pm_request("GET", BASE_PATH, query_params={"page": "1", "page_size": "10", "date": "2026-03-15"}, description=f"List matches filtered by scheduled date. {ADMIN_NOTE}")
create_req = build_pm_request("POST", BASE_PATH, CREATE_BODY_SUCCESS, description=f"Create a match shell; response is flat MatchListDto. {ADMIN_NOTE}")
create_bad_req = build_pm_request("POST", BASE_PATH, CREATE_BODY_BAD_REQUEST, description=f"Create match with incomplete next-match wiring to trigger a 400 domain validation error. {ADMIN_NOTE}")
get_req = build_pm_request("GET", ITEM_PATH, description=f"Get one match by ID; response is nested MatchDto. {ADMIN_NOTE}")
update_req = build_pm_request("PATCH", ITEM_PATH, UPDATE_BODY, description=f"Update scheduling/court assignment; response is flat MatchListDto. {ADMIN_NOTE}")
seed_req = build_pm_request("POST", f"{ITEM_PATH}/seed", MATCH_SEED_BODY, description=f"Seed pair slots; response is flat MatchListDto. {ADMIN_NOTE}")
unseed_a_req = build_pm_request("DELETE", f"{ITEM_PATH}/seed/a", description=f"Clear bracket slot A. {ADMIN_NOTE}")
unseed_b_req = build_pm_request("DELETE", f"{ITEM_PATH}/seed/b", description=f"Clear bracket slot B. {ADMIN_NOTE}")
start_req = build_pm_request("POST", f"{ITEM_PATH}/start", description=f"Mark the match as ongoing. {ADMIN_NOTE}")
complete_req = build_pm_request("POST", f"{ITEM_PATH}/complete", MATCH_COMPLETE_BODY, description=f"Complete the match and trigger bracket/standings effects. {ADMIN_NOTE}")
walkover_req = build_pm_request("POST", f"{ITEM_PATH}/walkover", MATCH_WALKOVER_BODY, description=f"Record a walkover. {ADMIN_NOTE}")
correct_score_req = build_pm_request("POST", f"{ITEM_PATH}/correct-score", MATCH_CORRECT_SCORE_BODY, description=f"Rewrite the recorded result of a completed match. {ADMIN_NOTE}")
reset_req = build_pm_request("POST", f"{ITEM_PATH}/reset", description=f"Clear row-local result fields and return status to pending; does not reverse bracket advancement or standings. {ADMIN_NOTE}")
clear_schedule_req = build_pm_request("POST", f"{ITEM_PATH}/clear-schedule", description=f"Clear court and schedule without changing lifecycle status. {ADMIN_NOTE}")

collection, out_file = load_or_create_collection()
ensure_collection_variables(collection, [
    "tournament_id", "match_id", "phase_id", "round_id", "court_id",
    "pair_a_id", "pair_b_id", "player_id", "community_id",
])
folder = find_or_create_folder(collection, FOLDER_NAME)

folder["item"] = [
    pm_item("List Matches (Default)", list_req_default, [
        pm_response("200 OK — Default", "OK", 200, example_lists["default"], list_req_default),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item("List Matches (By Phase ID)", list_req_phase, [pm_response("200 OK — By Phase ID", "OK", 200, example_lists["phase"], list_req_phase)]),
    pm_item("List Matches (By Round ID)", list_req_round, [pm_response("200 OK — By Round ID", "OK", 200, example_lists["round"], list_req_round)]),
    pm_item("List Matches (By Status)", list_req_status, [pm_response("200 OK — By Status", "OK", 200, example_lists["status"], list_req_status)]),
    pm_item("List Matches (By Court ID)", list_req_court, [pm_response("200 OK — By Court ID", "OK", 200, example_lists["court"], list_req_court)]),
    pm_item("List Matches (By Pair ID)", list_req_pair, [pm_response("200 OK — By Pair ID", "OK", 200, example_lists["pair"], list_req_pair)]),
    pm_item("List Matches (By Player ID)", list_req_player, [pm_response("200 OK — By Player ID", "OK", 200, example_lists["player"], list_req_player)]),
    pm_item("List Matches (By Community ID)", list_req_community, [pm_response("200 OK — By Community ID", "OK", 200, example_lists["community"], list_req_community)]),
    pm_item("List Matches (By Date)", list_req_date, [pm_response("200 OK — By Date", "OK", 200, example_lists["date"], list_req_date)]),
    pm_item("Create Match", create_req, [
        pm_response("200 OK", "OK", 200, example_create, create_req),
        pm_response("400 Bad Request", "Bad Request", 400, example_400, create_bad_req),
    ], event=[build_id_extraction_script(ENTITY, source="data")]),
    pm_item("Get Match by ID", get_req, [
        pm_response("200 OK", "OK", 200, example_get, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item("Update Match", update_req, [pm_response("200 OK", "OK", 200, example_update, update_req)]),
    pm_item("Seed Match", seed_req, [pm_response("200 OK", "OK", 200, example_seed, seed_req)]),
    pm_item("Unseed Match Slot A", unseed_a_req, [pm_response("200 OK", "OK", 200, example_unseed_a, unseed_a_req)]),
    pm_item("Unseed Match Slot B", unseed_b_req, [pm_response("200 OK", "OK", 200, example_unseed_b, unseed_b_req)]),
    pm_item("Start Match", start_req, [pm_response("200 OK", "OK", 200, example_start, start_req)]),
    pm_item("Complete Match", complete_req, [pm_response("200 OK", "OK", 200, example_complete, complete_req)]),
    pm_item("Walkover Match", walkover_req, [pm_response("200 OK", "OK", 200, example_walkover, walkover_req)]),
    pm_item("Correct Match Score", correct_score_req, [
        pm_response("200 OK", "OK", 200, example_correct_score, correct_score_req),
        pm_response("400 Bad Request — Not Completed", "Bad Request", 400, example_correct_score_400, correct_score_req),
    ]),
    pm_item("Reset Match", reset_req, [pm_response("200 OK", "OK", 200, example_reset, reset_req)]),
    pm_item("Clear Match Schedule", clear_schedule_req, [pm_response("200 OK", "OK", 200, example_clear_schedule, clear_schedule_req)]),
]

update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as file:
        json.dump(collection, file, indent=2)
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
