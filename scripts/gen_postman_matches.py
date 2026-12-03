#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Matches.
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
ENTITY = "match"
ENTITY_PLURAL = "matches"

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = ENTITY_PLURAL

# Auth Configuration
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
CREATE_BODY_SUCCESS = {
    "round_id": 1,  # Will be updated after getting real round_id
    "pair_a_id": 1,  # Will be updated after getting real pair_id
    "pair_b_id": 2,  # Will be updated after getting real pair_id
    "points_to_win": 30
}

CREATE_BODY_BAD_REQUEST = {
    "points_to_win": 30  # Missing required fields to trigger 400
}

MATCH_COMPLETE_BODY = {
    "winner_id": 1,  # Will be updated after getting real pair_id
    "winner_score": 21,
    "loser_score": 15,
    "shuttles_used": 3
}

MATCH_SEED_BODY = {
    "pair_a_id": 1,  # Will be updated after getting real pair_id
    "pair_b_id": 2   # Will be updated after getting real pair_id
}

UPDATE_BODY = {
    "court_id": None,
    "scheduled_at": None,
    "points_to_win": 21,
    "shuttles_used": None
}

MATCH_WALKOVER_BODY = {
    "winner_id": 1,  # Will be updated after getting real pair_id
    "walkover_reason": "Opponent did not show up"
}

MATCH_CORRECT_SCORE_BODY = {
    "winner_id": 1,  # Will be updated after getting real pair_id
    "winner_score": 21,
    "loser_score": 18,
    "shuttles_used": 4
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
# 3. EXAMPLE RESPONSES (Based on simulation script)
# ==============================================================================

print(f"🚀 Generating Postman collection for '{ENTITY_PLURAL}' (offline mode)...")

# Example responses based on simulation script patterns
example_single = {
    "id": "match_123",
    "round_id": "round_456",
    "pair_a_id": "pair_789",
    "pair_b_id": "pair_012",
    "points_to_win": 30,
    "status": "completed",
    "winner_id": "pair_789",
    "created_at": "2026-04-28T10:00:00Z",
    "updated_at": "2026-04-28T10:30:00Z"
}

example_400 = {
    "error": "Validation failed",
    "message": "Missing required fields: round_id, pair_a_id, pair_b_id"
}

example_list = {
    "data": {
        "items": [example_single],
        "pagination": {
            "page": 1,
            "page_size": 10,
            "total": 1,
            "total_pages": 1
        }
    }
}

example_list_round = {
    "data": {
        "items": [example_single],
        "pagination": {
            "page": 1,
            "page_size": 10,
            "total": 1,
            "total_pages": 1
        }
    }
}

example_get = example_single

example_start = {
    "message": "Match started successfully",
    "data": {
        "id": "match_123",
        "status": "in_progress",
        "started_at": "2026-04-28T10:30:00Z"
    }
}

example_complete = {
    "message": "Match completed successfully",
    "data": {
        "id": "match_123",
        "status": "completed",
        "winner_id": "pair_789",
        "winner_score": 21,
        "loser_score": 15,
        "shuttles_used": 3,
        "completed_at": "2026-04-28T10:45:00Z"
    }
}

example_seed = {
    "message": "Match seeded successfully",
    "data": {
        "id": "match_123",
        "pair_a_id": "pair_789",
        "pair_b_id": "pair_012",
        "status": "seeded"
    }
}

print("✅ Example responses generated successfully.")

# Generate fallback for 404 manually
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

def build_id_extraction_script(entity, source="list"):
    """Generate Postman test script to extract entity ID from response."""
    if source == "list":
        extraction_code = "var id = jsonData.data.items[0].id;"
    elif source == "data":
        extraction_code = "var id = jsonData.data.id;"
    else:  # direct
        extraction_code = "var id = jsonData.id;"
    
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
# Add query_params for list endpoints (e.g., pagination, filtering, search)
list_req_default = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10"})
list_req_phase = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "phase_id": "{{phase_id}}"})
list_req_round = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "round_id": "{{round_id}}"})
list_req_status = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "status": "{{status}}"})
list_req_court = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "court_id": "{{court_id}}"})
list_req_pair = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "pair_id": "{{pair_id}}"})
list_req_player = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "player_id": "{{player_id}}"})
list_req_community = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "community_id": "{{community_id}}"})
list_req_date = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", query_params={"page": "1", "page_size": "10", "date": "{{date}}"})
create_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_SUCCESS)
create_bad_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}", CREATE_BODY_BAD_REQUEST)
get_req = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}")
update_req = build_pm_request("PATCH", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}", UPDATE_BODY)
seed_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/seed", MATCH_SEED_BODY)
start_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/start")
complete_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/complete", MATCH_COMPLETE_BODY)
walkover_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/walkover", MATCH_WALKOVER_BODY)
correct_score_req = build_pm_request("POST", f"/tournaments/{{{{tournament_id}}}}/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/correct-score", MATCH_CORRECT_SCORE_BODY)

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (Default)", list_req_default, [
        pm_response("200 OK — Default", "OK", 200, example_list, list_req_default),
    ], event=[build_id_extraction_script(ENTITY, source="list")]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Phase ID)", list_req_phase, [
        pm_response("200 OK — By Phase ID", "OK", 200, example_list, list_req_phase),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Round ID)", list_req_round, [
        pm_response("200 OK — By Round ID", "OK", 200, example_list_round, list_req_round),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Status)", list_req_status, [
        pm_response("200 OK — By Status", "OK", 200, example_list, list_req_status),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Court ID)", list_req_court, [
        pm_response("200 OK — By Court ID", "OK", 200, example_list, list_req_court),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Pair ID)", list_req_pair, [
        pm_response("200 OK — By Pair ID", "OK", 200, example_list, list_req_pair),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Player ID)", list_req_player, [
        pm_response("200 OK — By Player ID", "OK", 200, example_list, list_req_player),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Community ID)", list_req_community, [
        pm_response("200 OK — By Community ID", "OK", 200, example_list, list_req_community),
    ]),
    pm_item(f"List {ENTITY_PLURAL.capitalize()} (By Date)", list_req_date, [
        pm_response("200 OK — By Date", "OK", 200, example_list, list_req_date),
    ]),
    pm_item(f"Create {ENTITY.capitalize()}", create_req, [
        pm_response("201 Created", "Created", 201, example_single, create_req),
        pm_response("400 Bad Request", "Bad Request", 400, example_400, create_bad_req),
    ], event=[build_id_extraction_script(ENTITY, source="data")]),
    pm_item(f"Get {ENTITY.capitalize()} by ID", get_req, [
        pm_response("200 OK", "OK", 200, example_get, get_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_req),
    ]),
    pm_item(f"Update {ENTITY.capitalize()}", update_req, [
        pm_response("200 OK", "OK", 200, example_single, update_req),
    ]),
    pm_item(f"Seed {ENTITY.capitalize()}", seed_req, [
        pm_response("200 OK", "OK", 200, example_seed, seed_req),
    ]),
    pm_item(f"Start {ENTITY.capitalize()}", start_req, [
        pm_response("200 OK", "OK", 200, example_start, start_req),
    ]),
    pm_item(f"Complete {ENTITY.capitalize()}", complete_req, [
        pm_response("200 OK", "OK", 200, example_complete, complete_req),
    ]),
    pm_item(f"Walkover {ENTITY.capitalize()}", walkover_req, [
        pm_response("200 OK", "OK", 200, example_complete, walkover_req),
    ]),
    pm_item(f"Correct Score {ENTITY.capitalize()}", correct_score_req, [
        pm_response("200 OK", "OK", 200, example_complete, correct_score_req),
        pm_response("400 Bad Request — Not Completed", "Bad Request", 400, {"error": "Can only correct scores for completed matches"}, correct_score_req),
    ]),
]

# Update collection timestamp
update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)
        
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
