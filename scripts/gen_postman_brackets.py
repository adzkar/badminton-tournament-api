#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for bracket generation.

Creates a disposable tournament and phases, captures real bracket-generation
responses, and updates the brackets folder in postman/api_collection.json.
POST /tournaments/{tournament_id}/brackets/generate is protected for
admin/superadmin tournament access. Successful generation is exactly HTTP 200
and returns the unenveloped GeneratedBracketDto as the complete response body.
"""

import os
import json
import urllib.request
import urllib.error

from postman_smoke_fixture import (
    FixtureError,
    create_tournament,
    make_http_call as fixture_http_call,
    response_data,
)

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")
FOLDER_NAME = "brackets"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", ""),
}

BRACKET_GENERATE_BODY = {
    "phase_id": "{{phase_id}}",
    "rounds": [
        {"name": "Quarterfinals", "sequence": 1, "match_count": 4, "points_to_win": 21},
        {"name": "Semifinals", "sequence": 2, "match_count": 2, "points_to_win": 21},
        {"name": "Final", "sequence": 3, "match_count": 1, "points_to_win": 21},
    ],
    "second_place_slots": 2,
    "include_third_place_match": True,
}
BRACKET_GENERATE_BAD_REQUEST = {
    "phase_id": "{{phase_id}}",
    "rounds": [
        {"name": "Final", "sequence": 1, "match_count": 1, "points_to_win": 21}
    ],
    "second_place_slots": -1,
    "include_third_place_match": False,
}


def make_http_call(method, path, token=None, body=None):
    return fixture_http_call(BASE_URL, method, path, token, body)


def require_status(expected, status, response, label):
    if status != expected:
        print(f"❌ {label}: expected {expected}, got {status}. Response: {response}")
        exit(1)
    return response


print(f"🚀 Starting Dynamic Smoke Test for 'brackets' against {BASE_URL}...")

token = os.environ.get("TEST_AUTH_TOKEN")
if token:
    print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected smoke-test setup.")
else:
    print("🔑 Authenticating via /auth/login...")
    status, auth_response = make_http_call("POST", "/auth/login", body=LOGIN_PAYLOAD)
    require_status(200, status, auth_response, "login")
    token = auth_response.get("data", {}).get("token") if isinstance(auth_response, dict) else None
    if not token:
        print("❌ Could not extract token from login response data.token!")
        print(f"Available keys: {auth_response.keys() if isinstance(auth_response, dict) else 'Not a dict'}")
        exit(1)
    print("✔ Token acquired.")

print("🧪 Creating a disposable tournament for bracket smoke tests...")
try:
    tournament_id = create_tournament(BASE_URL, token, "Brackets Smoke")
except FixtureError as error:
    print(f"❌ Failed to create disposable tournament fixture: {error}")
    exit(1)
print(f"✔ Using smoke-test tournament_id: {tournament_id}")

print("🧪 Creating a group phase for invalid-phase-type capture...")
status, group_phase_response = make_http_call(
    "POST",
    f"/tournaments/{tournament_id}/phases",
    token,
    {"phase_type": "group", "name": "Group Stage", "sequence": 1},
)
require_status(200, status, group_phase_response, "create group phase")
group_phase_id = response_data(group_phase_response, "create group phase").get("id")

print("🧪 Creating a knockout phase for bracket generation...")
status, knockout_phase_response = make_http_call(
    "POST",
    f"/tournaments/{tournament_id}/phases",
    token,
    {"phase_type": "knockout", "name": "Main Knockout", "sequence": 2},
)
require_status(200, status, knockout_phase_response, "create knockout phase")
knockout_phase_id = response_data(knockout_phase_response, "create knockout phase").get("id")

bracket_path = f"/tournaments/{tournament_id}/brackets/generate"
live_generate_body = {
    "phase_id": knockout_phase_id,
    "rounds": BRACKET_GENERATE_BODY["rounds"],
    "second_place_slots": 2,
    "include_third_place_match": True,
}

print("🧪 Testing POST /tournaments/{tournament_id}/brackets/generate without token (expect 401)...")
status, example_401 = make_http_call("POST", bracket_path, body=live_generate_body)
require_status(401, status, example_401, "unauthenticated bracket generation")

print("🧪 Testing POST /tournaments/{tournament_id}/brackets/generate (negative slots, expect 400)...")
negative_slots_body = dict(live_generate_body)
negative_slots_body["second_place_slots"] = -1
status, example_400 = make_http_call("POST", bracket_path, token, negative_slots_body)
require_status(400, status, example_400, "bracket generation bad request")

print("🧪 Testing POST /tournaments/{tournament_id}/brackets/generate with a group phase (expect 400)...")
invalid_phase_body = dict(live_generate_body)
invalid_phase_body["phase_id"] = group_phase_id
status, example_400_phase_type = make_http_call("POST", bracket_path, token, invalid_phase_body)
require_status(400, status, example_400_phase_type, "bracket generation invalid phase type")

print("🧪 Testing POST /tournaments/{tournament_id}/brackets/generate (Success)...")
status, example_generated_bracket = make_http_call("POST", bracket_path, token, live_generate_body)
require_status(200, status, example_generated_bracket, "generate bracket")
if not isinstance(example_generated_bracket, dict) or "rounds_created" not in example_generated_bracket:
    print(f"❌ Generated bracket response is not the expected unenveloped DTO: {example_generated_bracket}")
    exit(1)

print("✅ Smoke tests passed. Real data captured successfully.")

# ==============================================================================
# POSTMAN COLLECTION BUILDER
# ==============================================================================

def build_pm_request(method, path, body=None, auth_required=True, description=None):
    headers = [{"key": "Content-Type", "value": "application/json"}]
    if auth_required:
        headers.append({"key": "Authorization", "value": "Bearer {{token}}"})
    request = {
        "method": method,
        "header": headers,
        "url": {
            "raw": f"{{{{base_url}}}}{path}",
            "host": ["{{base_url}}"],
            "path": [part for part in path.split("/") if part],
        },
    }
    if body:
        request["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    if description:
        request["description"] = description
    return request


def pm_item(name, request, responses=None):
    return {"name": name, "request": request, "response": responses or []}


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


ADMIN_NOTE = "Protected: requires authentication and the admin or superadmin role (tournament-scoped)."
GENERATE_PATH = "/tournaments/{{tournament_id}}/brackets/generate"
generate_req = build_pm_request(
    "POST",
    GENERATE_PATH,
    BRACKET_GENERATE_BODY,
    description=(
        "Generate an entire knockout bracket atomically. Returns HTTP 200 with the "
        f"unenveloped GeneratedBracketDto as the complete response body. {ADMIN_NOTE}"
    ),
)
generate_bad_req = build_pm_request(
    "POST",
    GENERATE_PATH,
    BRACKET_GENERATE_BAD_REQUEST,
    description=f"Generate bracket with negative second_place_slots to trigger a 400 domain validation error. {ADMIN_NOTE}",
)

collection, out_file = load_or_create_collection()
ensure_collection_variables(collection, ["tournament_id", "phase_id"])
folder = find_or_create_folder(collection, FOLDER_NAME)
folder["item"] = [
    pm_item("Generate Bracket", generate_req, [
        pm_response("200 OK", "OK", 200, example_generated_bracket, generate_req),
        pm_response("400 Bad Request — Negative Slots", "Bad Request", 400, example_400, generate_bad_req),
        pm_response("400 Bad Request — Invalid Phase Type", "Bad Request", 400, example_400_phase_type, generate_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, generate_req),
    ]),
]
update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as file:
        json.dump(collection, file, indent=2)
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
