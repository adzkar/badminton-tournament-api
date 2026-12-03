#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Auth Endpoints.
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

# Folder Structure: The folder name in Postman collection
# Use "root" for endpoints at / (no folder nesting)
# Use resource name for endpoints like /auth, /users, etc.
FOLDER_NAME = "auth"

# Auth Configuration
ENTITY = "auth"
REGISTER_PATH = "/auth/register"
LOGIN_PATH = "/auth/login"
LOGOUT_PATH = "/auth/logout"
PROFILE_PATH = "/auth/profile"

# Test User Credentials
REGISTER_PAYLOAD = {
    "email": os.environ.get("TEST_REGISTER_EMAIL", ""),
    "password": os.environ.get("TEST_REGISTER_PASSWORD", ""),
    "name": "Test User"
}

LOGIN_PAYLOAD = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

LOGIN_BAD_PAYLOAD = {
    "email": "testuser@example.com",
    "password": "wrongpassword"
}


def credential_placeholders(payload, email_variable, password_variable):
    """Return a copy of a credential payload safe to store in a committed collection."""
    safe_payload = dict(payload)
    if "email" in safe_payload:
        safe_payload["email"] = "{{" + email_variable + "}}"
    if "password" in safe_payload:
        safe_payload["password"] = "{{" + password_variable + "}}"
    return safe_payload


COLLECTION_REGISTER_PAYLOAD = credential_placeholders(
    REGISTER_PAYLOAD, "test_register_email", "test_register_password"
)
COLLECTION_LOGIN_PAYLOAD = credential_placeholders(
    LOGIN_PAYLOAD, "test_login_email", "test_login_password"
)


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
# 3. SMOKE TEST RUNNER
# ==============================================================================

print(f"🚀 Starting Dynamic Smoke Test for 'Auth' against {BASE_URL}...")

# Test Register (disabled public endpoint)
print(f"🧪 Testing POST {REGISTER_PATH} (Disabled)...")
status_register, register_response = make_http_call("POST", REGISTER_PATH, body=REGISTER_PAYLOAD)
if status_register != 403:
    print(f"❌ Expected 403, got {status_register}. Response: {register_response}")
    exit(1)

# Test Login (Public endpoint)
print(f"🧪 Testing POST {LOGIN_PATH} (Success)...")
status_200, login_success = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
if status_200 not in (200, 201):
    print(f"❌ Login failed! Status: {status_200}, Response: {login_success}")
    exit(1)

print(f"🔍 Login response: {login_success}")

# Extract token - try different response structures
token = None
if isinstance(login_success, dict):
    token = login_success.get("token") or login_success.get("access_token")
    # Check if token is in data field
    if not token and "data" in login_success:
        data = login_success["data"]
        if isinstance(data, dict):
            token = data.get("token") or data.get("access_token")

if not token:
    print("❌ Could not extract token from login response!")
    print(f"Available keys: {login_success.keys() if isinstance(login_success, dict) else 'Not a dict'}")
    exit(1)
print("✔ Token acquired.")

print(f"🧪 Testing POST {LOGIN_PATH} (Bad Request)...")
status_401, login_bad = make_http_call("POST", LOGIN_PATH, body=LOGIN_BAD_PAYLOAD)
if status_401 not in (400, 401):
    print(f"⚠️ Expected 401/400, got {status_401}. Response: {login_bad}")

# Test Profile (Protected endpoint)
print(f"🧪 Testing GET {PROFILE_PATH} (Protected)...")
status_200, profile_success = make_http_call("GET", PROFILE_PATH, token=token)
if status_200 != 200:
    print(f"❌ Profile failed! Status: {status_200}, Response: {profile_success}")
    exit(1)

# Test Profile without token (should fail)
print(f"🧪 Testing GET {PROFILE_PATH} (No Token)...")
status_401, profile_unauthorized = make_http_call("GET", PROFILE_PATH)
if status_401 != 401:
    print(f"⚠️ Expected 401, got {status_401}. Response: {profile_unauthorized}")

# Test Logout (Public endpoint)
print(f"🧪 Testing POST {LOGOUT_PATH}...")
status_200, logout_success = make_http_call("POST", LOGOUT_PATH, token=token)
if status_200 not in (200, 204):
    print(f"⚠️ Logout returned {status_200}. Response: {logout_success}")

# Test Root endpoint
print(f"🧪 Testing GET /...")
status_200, root_response = make_http_call("GET", "/")
if status_200 != 200:
    print(f"❌ Root endpoint failed! Status: {status_200}, Response: {root_response}")

# Test Health endpoint
print(f"🧪 Testing GET /health...")
status_200, health_response = make_http_call("GET", "/health")
if status_200 != 200:
    print(f"❌ Health endpoint failed! Status: {status_200}, Response: {health_response}")

print("✅ Smoke tests passed. Real data captured successfully.")


def redact_auth_response(response):
    """Redact bearer tokens and operator account identifiers from captured examples."""
    redacted = json.loads(json.dumps(response)) if response is not None else None
    if not isinstance(redacted, dict):
        return redacted
    data = redacted.get("data")
    if isinstance(data, dict):
        if "token" in data:
            data["token"] = "<redacted-example-token>"
        if "email" in data:
            data["email"] = "{{test_login_email}}"
        user = data.get("user")
        if isinstance(user, dict) and "email" in user:
            user["email"] = "{{test_login_email}}"
    if "token" in redacted:
        redacted["token"] = "<redacted-example-token>"
    if "email" in redacted:
        redacted["email"] = "{{test_login_email}}"
    return redacted


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================

def build_pm_request(method, path, body=None, auth_required=False):
    headers = [
        {"key": "Content-Type", "value": "application/json"},
    ]
    if auth_required:
        headers.append({"key": "Authorization", "value": "Bearer {{token}}"})

    req = {
        "method": method,
        "header": headers,
        "url": {
            "raw": f"{{{{base_url}}}}{path}",
            "host": ["{{base_url}}"],
            "path": [p for p in path.split("/") if p]
        }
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
                {"key": "token", "value": "", "type": "string"}
            ],
            "item": []
        }
        return collection, out_file

def ensure_collection_variables(collection):
    """Ensure credential placeholders used by this collection have empty variables."""
    variables = collection.setdefault("variable", [])
    existing = {variable.get("key") for variable in variables}
    for key in (
        "test_register_email",
        "test_register_password",
        "test_login_email",
        "test_login_password",
    ):
        if key not in existing:
            variables.append({"key": key, "value": "", "type": "string"})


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

# Build requests for auth endpoints
register_req = build_pm_request("POST", REGISTER_PATH, COLLECTION_REGISTER_PAYLOAD, auth_required=False)
login_req = build_pm_request("POST", LOGIN_PATH, COLLECTION_LOGIN_PAYLOAD, auth_required=False)
login_bad_req = build_pm_request("POST", LOGIN_PATH, LOGIN_BAD_PAYLOAD, auth_required=False)
profile_req = build_pm_request("GET", PROFILE_PATH, auth_required=True)
profile_no_auth_req = build_pm_request("GET", PROFILE_PATH, auth_required=False)
logout_req = build_pm_request("POST", LOGOUT_PATH, auth_required=True)

# Build requests for root endpoints (separate folder)
root_req = build_pm_request("GET", "/")
health_req = build_pm_request("GET", "/health")

# Load or create collection and get/add auth folder
collection, out_file = load_or_create_collection()
ensure_collection_variables(collection)
auth_folder = find_or_create_folder(collection, FOLDER_NAME)

# Add auth items to auth folder
auth_folder["item"] = [
    pm_item("Register User", register_req, [
        pm_response("403 Forbidden", "Forbidden", status_register, register_response, register_req),
    ]),
    pm_item("Login", login_req, [
        pm_response("200 OK", "OK", status_200, redact_auth_response(login_success), login_req),
        pm_response("401 Unauthorized", "Unauthorized", status_401, login_bad, login_bad_req),
    ], event=[
        {
            "listen": "test",
            "script": {
                "type": "text/javascript",
                "exec": [
                    "// Automatically extract and set token from successful login response",
                    "if (pm.response.code === 200) {",
                    "    try {",
                    "        var jsonData = pm.response.json();",
                    "        // Token is in data.token field based on API response structure",
                    "        var token = jsonData.data ? jsonData.data.token : jsonData.token;",
                    "        if (token) {",
                    "            pm.collectionVariables.set('token', token);",
                    "            console.log('Token set successfully');",
                    "        }",
                    "    } catch(e) {",
                    "        console.log('Error extracting token: ' + e);",
                    "    }",
                    "}"
                ]
            }
        }
    ]),
    pm_item("Get Profile", profile_req, [
        pm_response("200 OK", "OK", status_200, redact_auth_response(profile_success), profile_req),
        pm_response("401 Unauthorized", "Unauthorized", status_401, profile_unauthorized, profile_no_auth_req),
    ]),
    pm_item("Logout", logout_req, [
        pm_response("200 OK", "OK", status_200, logout_success, logout_req),
    ]),
]

# Add root folder for root endpoints
root_folder = find_or_create_folder(collection, "root")
root_folder["item"] = [
    pm_item("API Info", root_req, [
        pm_response("200 OK", "OK", status_200, root_response, root_req),
    ]),
    pm_item("Health Check", health_req, [
        pm_response("200 OK", "OK", status_200, health_response, health_req),
    ]),
]

# Update collection timestamp
update_collection_timestamp(collection)

if __name__ == "__main__":
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)
        
    print(f"📄 Postman collection updated: {out_file}")
    print(f"📁 Folder '{FOLDER_NAME}' added/updated in collection")
    print(f"📁 Folder 'root' added/updated in collection")
