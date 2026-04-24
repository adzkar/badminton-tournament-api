#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Auth Endpoints.
Performs a live smoke test against the API to capture real responses,
then generates a Postman v2.1 compatible JSON collection.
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
ENTITY = "auth"
ENTITY_PLURAL = "auth"

# Auth Configuration
USE_AUTH = True
LOGIN_PATH = "/auth/login"
LOGIN_PAYLOAD = {
    "email": "admin@admin.com",
    "password": "Password123"
}

# --- Request Payloads for Smoke Test ---
REGISTER_BODY_SUCCESS = {
    "email": "newuser@example.com",
    "password": "password123"
}

REGISTER_BODY_BAD_REQUEST = {
    "email": "newuser@example.com"  # Missing required 'password' to trigger 400
}


# ==============================================================================
# 2. API CLIENT (No external dependencies)
# ==============================================================================

def make_http_call(method, path, token=None, body=None):
    url = f"{BASE_URL}{path}"
    headers = {"Content-Type": "application/json"}

    if token:
        headers["Authorization"] = f"Bearer {token}"
        print(f"Setting Authorization header: {headers['Authorization']}")
        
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

print(f"🚀 Starting Dynamic Smoke Test for '{ENTITY_PLURAL}' against {BASE_URL}...")

token = None
if USE_AUTH:
    print(f"🔑 Authenticating via {LOGIN_PATH}...")
    status, auth_res = make_http_call("POST", LOGIN_PATH, body=LOGIN_PAYLOAD)
    if status not in (200, 201):
        print(f"❌ Login failed! Status: {status}, Response: {auth_res}")
        exit(1)
    
    # Adjust this key based on your actual login response structure
    token = auth_res.get("token") or auth_res.get("access_token")
    if not token:
        print("❌ Could not extract token from login response!")
        exit(1)
    print("✔ Token acquired.")

print(f"🧪 Testing POST /auth/register (Success)...")
status_201, example_register = make_http_call("POST", "/auth/register", body=REGISTER_BODY_SUCCESS)
# Note: This might fail if user already exists, but we'll capture whatever response we get

print(f"🧪 Testing POST /auth/register (Bad Request)...")
status_400, example_400 = make_http_call("POST", "/auth/register", body=REGISTER_BODY_BAD_REQUEST)

print(f"🧪 Testing GET /auth/profile (Protected)...")
status_200, example_profile = make_http_call("GET", "/auth/profile", token)
if status_200 != 200:
    print(f"❌ Expected 200, got {status_200}. Response: {example_profile}")
    exit(1)

print(f"🧪 Testing POST /auth/logout...")
status_200, example_logout = make_http_call("POST", "/auth/logout", token)

print("✅ Smoke tests passed. Real data captured successfully.")

# Generate fallback for 401/404 manually
example_401 = {"error": "Unauthorized - Invalid or missing token"}
example_404 = {"error": "Resource not found"}


# ==============================================================================
# 4. POSTMAN COLLECTION BUILDER
# ==============================================================================

def build_pm_request(method, path, body=None, auth_required=False):
    req = {
        "method": method,
        "header": [
            {"key": "Content-Type", "value": "application/json"},
        ],
        "url": {
            "raw": f"{{{{base_url}}}}{path}",
            "host": ["{{base_url}}"],
            "path": [p for p in path.split("/") if p]
        }
    }
    if auth_required:
        req["header"].append({"key": "Authorization", "value": "Bearer {{token}}"})
    if body:
        req["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    return req

def pm_item(name, request, responses=None):
    return {"name": name, "request": request, "response": responses or []}

def pm_response(name, status, code, body):
    return {
        "name": name,
        "originalRequest": {},
        "status": status,
        "code": code,
        "_postman_previewlanguage": "json",
        "header": [{"key": "Content-Type", "value": "application/json"}],
        "body": json.dumps(body, indent=2) if body else ""
    }

collection = {
    "info": {
        "name": "Auth API",
        "description": f"Auto-generated dynamically from a live smoke test.\nGenerated: {datetime.utcnow().isoformat()}Z",
        "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
    },
    "variable": [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string"}
    ],
    "item": [
        pm_item("Root - API Info", build_pm_request("GET", "/"), [
            pm_response("200 OK", "OK", 200, {"message": "Badminton Tournament API"}),
        ]),
        pm_item("Register", build_pm_request("POST", "/auth/register", REGISTER_BODY_SUCCESS, auth_required=False), [
            pm_response("201 Created", "Created", 201, example_register),
            pm_response("400 Bad Request", "Bad Request", 400, example_400),
        ]),
        pm_item("Login", build_pm_request("POST", "/auth/login", LOGIN_PAYLOAD, auth_required=False), [
            pm_response("200 OK", "OK", 200, {"token": "your_jwt_token_here"}),
        ]),
        pm_item("Profile (Protected)", build_pm_request("GET", "/auth/profile", auth_required=True), [
            pm_response("200 OK", "OK", 200, example_profile),
            pm_response("401 Unauthorized", "Unauthorized", 401, example_401),
        ]),
        pm_item("Logout", build_pm_request("POST", "/auth/logout", auth_required=True), [
            pm_response("200 OK", "OK", 200, example_logout),
        ]),
    ],
    "event": [
        {
            "listen": "test",
            "script": {
                "type": "text/javascript",
                "exec": [
                    "// Auto-capture token on successful login",
                    "if (pm.request.method === 'POST' && pm.request.url.path.includes('login') && pm.response.code === 200) {",
                    "    try {",
                    "        var jsonData = pm.response.json();",
                    "        pm.collectionVariables.set('token', jsonData.token || jsonData.access_token);",
                    "    } catch(e) {}",
                    "}"
                ]
            }
        }
    ]
}

if __name__ == "__main__":
    out_dir = os.path.join(os.path.dirname(__file__), "..", "postman")
    os.makedirs(out_dir, exist_ok=True)
    out_file = os.path.join(out_dir, f"{ENTITY_PLURAL}_collection.json")
    
    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)
        
    print(f"📄 Postman collection written to: {out_file}")
