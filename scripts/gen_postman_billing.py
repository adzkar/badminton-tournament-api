#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for billing endpoints.

Creates a disposable tournament/player/payment fixture, captures all six live
billing read responses, and updates the billing folder in
postman/api_collection.json. Billing endpoints are protected administrative
reads and intentionally return endpoint-specific top-level {"data": ...}
wrappers rather than the standard {"message", "data"} success envelope.
"""

import os
import json
import uuid
import urllib.request
import urllib.error

from postman_smoke_fixture import (
    FixtureError,
    add_billing_payment_fixture,
    create_base_tournament_fixture,
)

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")
FOLDER_NAME = "billing"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", ""),
}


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


print(f"🚀 Starting Dynamic Smoke Test for 'billing' against {BASE_URL}...")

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

print("🧪 Creating a disposable tournament/payment fixture for billing smoke tests...")
try:
    fixture = create_base_tournament_fixture(BASE_URL, token, "Billing Smoke")
    add_billing_payment_fixture(BASE_URL, token, fixture)
except FixtureError as error:
    print(f"❌ Failed to create disposable billing fixture: {error}")
    exit(1)

tournament_id = fixture["tournament_id"]
community_id = fixture["community_id"]
player_id = fixture["player_ids"][0]
print(f"✔ Using smoke-test tournament_id: {tournament_id}")
print(f"✔ Using smoke-test player_id: {player_id}")
print(f"✔ Using smoke-test community_id: {community_id}")

player_base = f"/tournaments/{tournament_id}/billing/players/{player_id}"
community_base = f"/tournaments/{tournament_id}/billing/communities/{community_id}"

print("🧪 Testing player billing endpoints...")
status, example_player_outstanding = make_http_call("GET", f"{player_base}/outstanding", token)
require_status(200, status, example_player_outstanding, "player outstanding")
status, example_player_receipts = make_http_call("GET", f"{player_base}/receipts", token)
require_status(200, status, example_player_receipts, "player receipts")
status, example_player_summary = make_http_call("GET", f"{player_base}/summary", token)
require_status(200, status, example_player_summary, "player summary")

print("🧪 Testing community billing endpoints...")
status, example_community_outstanding = make_http_call("GET", f"{community_base}/outstanding?page=1&page_size=20", token)
require_status(200, status, example_community_outstanding, "community outstanding")
status, example_community_receipts = make_http_call("GET", f"{community_base}/receipts?page=1&page_size=20", token)
require_status(200, status, example_community_receipts, "community receipts")
status, example_community_summary = make_http_call("GET", f"{community_base}/summary", token)
require_status(200, status, example_community_summary, "community summary")

print("🧪 Testing player billing without token (expect 401)...")
status, example_401 = make_http_call("GET", f"{player_base}/outstanding")
require_status(401, status, example_401, "unauthenticated billing read")

print("🧪 Testing player billing with a missing player (expect 404)...")
missing_player = str(uuid.uuid4())
status, example_404 = make_http_call("GET", f"/tournaments/{tournament_id}/billing/players/{missing_player}/outstanding", token)
require_status(404, status, example_404, "missing player billing read")

print("✅ Smoke tests passed. Real data captured successfully.")

# ==============================================================================
# POSTMAN COLLECTION BUILDER
# ==============================================================================

def build_pm_request(method, path, query_params=None, description=None):
    url_obj = {
        "raw": f"{{{{base_url}}}}{path}",
        "host": ["{{base_url}}"],
        "path": [part for part in path.split("/") if part],
    }
    if query_params:
        query_string = "&".join([f"{key}={value}" for key, value in query_params.items()])
        url_obj["raw"] = f"{{{{base_url}}}}{path}?{query_string}"
        url_obj["query"] = [{"key": key, "value": value} for key, value in query_params.items()]
    request = {
        "method": method,
        "header": [
            {"key": "Content-Type", "value": "application/json"},
            {"key": "Authorization", "value": "Bearer {{token}}"},
        ],
        "url": url_obj,
    }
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
        "body": json.dumps(body, indent=2) if isinstance(body, (dict, list)) else (body or ""),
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


ADMIN_NOTE = (
    "Protected: requires authentication and admin/superadmin tournament access. "
    "Response uses the endpoint-specific top-level data wrapper without message."
)
PLAYER_BASE = "/tournaments/{{tournament_id}}/billing/players/{{player_id}}"
COMMUNITY_BASE = "/tournaments/{{tournament_id}}/billing/communities/{{community_id}}"

player_outstanding_req = build_pm_request("GET", f"{PLAYER_BASE}/outstanding", description=f"Get player outstanding balances. {ADMIN_NOTE}")
player_receipts_req = build_pm_request("GET", f"{PLAYER_BASE}/receipts", description=f"Get player payment receipts. {ADMIN_NOTE}")
player_summary_req = build_pm_request("GET", f"{PLAYER_BASE}/summary", description=f"Get player billing summary. {ADMIN_NOTE}")
community_outstanding_req = build_pm_request("GET", f"{COMMUNITY_BASE}/outstanding", query_params={"page": "1", "page_size": "20"}, description=f"Get paginated community outstanding balances. {ADMIN_NOTE}")
community_receipts_req = build_pm_request("GET", f"{COMMUNITY_BASE}/receipts", query_params={"page": "1", "page_size": "20"}, description=f"Get paginated community receipts. {ADMIN_NOTE}")
community_summary_req = build_pm_request("GET", f"{COMMUNITY_BASE}/summary", description=f"Get aggregate community billing summary. {ADMIN_NOTE}")

collection, out_file = load_or_create_collection()
ensure_collection_variables(collection, ["tournament_id", "player_id", "community_id"])
folder = find_or_create_folder(collection, FOLDER_NAME)
folder["item"] = [
    pm_item("Get Player Outstanding", player_outstanding_req, [
        pm_response("200 OK", "OK", 200, example_player_outstanding, player_outstanding_req),
        pm_response("401 Unauthorized", "Unauthorized", 401, example_401, player_outstanding_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, player_outstanding_req),
    ]),
    pm_item("Get Player Receipts", player_receipts_req, [
        pm_response("200 OK", "OK", 200, example_player_receipts, player_receipts_req),
    ]),
    pm_item("Get Player Billing Summary", player_summary_req, [
        pm_response("200 OK", "OK", 200, example_player_summary, player_summary_req),
    ]),
    pm_item("Get Community Outstanding", community_outstanding_req, [
        pm_response("200 OK", "OK", 200, example_community_outstanding, community_outstanding_req),
    ]),
    pm_item("Get Community Receipts", community_receipts_req, [
        pm_response("200 OK", "OK", 200, example_community_receipts, community_receipts_req),
    ]),
    pm_item("Get Community Billing Summary", community_summary_req, [
        pm_response("200 OK", "OK", 200, example_community_summary, community_summary_req),
    ]),
]
update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as file:
        json.dump(collection, file, indent=2)
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
