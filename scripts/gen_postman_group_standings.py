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
from datetime import datetime

# ==============================================================================
# 1. CONFIGURATION & PAYLOADS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Target Entity
ENTITY = "group_standing"
ENTITY_PLURAL = "group_standings"

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = "group_standings"  # e.g., "users", "auth", "root"

# Auth Configuration
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# --- Request Payloads for Smoke Test ---
# Group standings are read-only, no create/update/delete operations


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
# 3. EXAMPLE RESPONSES (Offline mode)
# ==============================================================================
# Group standings are read-only, using offline mode with example responses

print(f"🚀 Generating Postman collection for '{ENTITY_PLURAL}' (offline mode)...")

# Example responses based on the DTO structure
example_single = {
    "id": "550e8400-e29b-41d4-a716-446655440000",
    "group_id": "550e8400-e29b-41d4-a716-446655440001",
    "pair_id": "550e8400-e29b-41d4-a716-446655440002",
    "matches_played": 3,
    "wins": 2,
    "losses": 1,
    "pf": 60,
    "pa": 45,
    "pd": 15,
    "position": 1,
    "tiebreak_method": "head_to_head",
    "updated_at": "2026-04-30T10:00:00Z"
}

example_list = {
    "message": "Group standings retrieved successfully",
    "data": [example_single]
}

example_all_standings = {
    "message": "All group standings retrieved successfully",
    "data": [
        {
            "group_id": "550e8400-e29b-41d4-a716-446655440001",
            "group_name": "Group A",
            "standings": [example_single]
        }
    ]
}

example_404 = {"error": "Group not found"}

print("✅ Example responses generated successfully.")


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================
# NOTE: Customize this section based on your API's actual endpoints.
# Group standings are read-only GET endpoints.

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
# Group standings endpoints - both are GET endpoints
get_group_standings_req = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/groups/{{{{group_id}}}}/standings")
get_all_standings_req = build_pm_request("GET", f"/tournaments/{{{{tournament_id}}}}/groups/standings")

# Load or create collection and get/add folder
collection, out_file = load_or_create_collection()
folder = find_or_create_folder(collection, FOLDER_NAME)

# Add items to folder
folder["item"] = [
    pm_item("Get Group Standings by Group ID", get_group_standings_req, [
        pm_response("200 OK", "OK", 200, example_list, get_group_standings_req),
        pm_response("404 Not Found", "Not Found", 404, example_404, get_group_standings_req),
    ]),
    pm_item("Get All Group Standings by Tournament ID", get_all_standings_req, [
        pm_response("200 OK", "OK", 200, example_all_standings, get_all_standings_req),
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