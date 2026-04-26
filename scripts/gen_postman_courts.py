#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Courts.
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
ENTITY = "court"
ENTITY_PLURAL = "courts"

# Folder Structure
FOLDER_NAME = ENTITY_PLURAL

# Auth Configuration
USE_AUTH = True
REGISTER_PATH = "/auth/register"
LOGIN_PATH = "/auth/login"

# Superadmin credentials (full access)
SUPERADMIN_REGISTER_PAYLOAD = {
    "email": "superadmin@test.com",
    "password": "superadmin123",
    "name": "Super Admin"
}
SUPERADMIN_LOGIN_PAYLOAD = {
    "email": "superadmin@test.com",
    "password": "superadmin123"
}

# Admin credentials (contextual access)
ADMIN_REGISTER_PAYLOAD = {
    "email": "admin@test.com",
    "password": "admin123",
    "name": "Tournament Admin"
}
ADMIN_LOGIN_PAYLOAD = {
    "email": "admin@test.com",
    "password": "admin123"
}

# ==============================================================================
# 2. HELPER FUNCTIONS
# ==============================================================================

def make_request(method, path, body=None, token=None):
    """Make HTTP request and return status, response body, and headers."""
    url = f"{BASE_URL}{path}"
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    
    data = json.dumps(body).encode("utf-8") if body else None
    
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    
    try:
        with urllib.request.urlopen(req) as response:
            status = response.status
            body = response.read().decode("utf-8")
            return status, body, dict(response.headers)
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8"), dict(e.headers) if e.headers else {}
    except Exception as e:
        return 0, str(e), {}

def register_and_login(register_payload, login_payload):
    """Register a user and login to get token."""
    # Register (may fail if user already exists)
    status, body, _ = make_request("POST", REGISTER_PATH, register_payload)
    print(f"Register: {status} - {body[:100] if len(body) > 100 else body}")
    
    # Login
    status, body, _ = make_request("POST", LOGIN_PATH, login_payload)
    print(f"Login: {status} - {body[:100] if len(body) > 100 else body}")
    
    if status == 200:
        data = json.loads(body)
        return data.get("data", {}).get("token")
    return None

def create_tournament(token, name="Test Tournament"):
    """Create a test tournament for court operations."""
    body = {
        "name": name,
        "started_at": "2026-06-15",
        "ended_at": "2026-06-20",
        "registration_fee": 50000,
        "shuttle_deposit": 20000,
        "shuttle_price": 5000,
        "status": "upcoming"
    }
    status, response, _ = make_request("POST", "/tournaments", body, token)
    print(f"Create tournament '{name}': {status} - {response[:200] if len(response) > 200 else response}")
    if status == 200:
        return json.loads(response)["data"]["id"]
    return None

def assign_admin_to_tournament(user_id, tournament_id, superadmin_token):
    """Assign admin to a tournament."""
    body = {"tournament_ids": [tournament_id]}
    status, response, _ = make_request("PUT", f"/users/{user_id}", body, superadmin_token)
    print(f"Assign admin to tournament: {status}")
    return status == 200

# ==============================================================================
# 3. SMOKE TEST SCENARIOS
# ==============================================================================

def run_smoke_test():
    """Run smoke test for court endpoints with RBAC verification."""
    print("\n" + "="*60)
    print("COURTS RBAC SMOKE TEST")
    print("="*60 + "\n")
    
    # Step 1: Register and login as superadmin
    print("Step 1: Superadmin setup")
    print("-" * 40)
    superadmin_token = register_and_login(SUPERADMIN_REGISTER_PAYLOAD, SUPERADMIN_LOGIN_PAYLOAD)
    if not superadmin_token:
        print("❌ Failed to get superadmin token")
        return
    
    # Step 2: Register and login as admin
    print("\nStep 2: Admin setup")
    print("-" * 40)
    admin_token = register_and_login(ADMIN_REGISTER_PAYLOAD, ADMIN_LOGIN_PAYLOAD)
    if not admin_token:
        print("❌ Failed to get admin token")
        return
    
    # Get admin user_id
    status, profile_response, _ = make_request("GET", "/auth/profile", None, admin_token)
    admin_user_id = json.loads(profile_response)["data"]["id"] if status == 200 else None
    print(f"Admin user_id: {admin_user_id}")
    
    # Step 3: Create two tournaments (using superadmin token)
    print("\nStep 3: Create tournaments")
    print("-" * 40)
    tournament1_id = create_tournament(superadmin_token, "Tournament A")
    tournament2_id = create_tournament(superadmin_token, "Tournament B")
    print(f"Tournament A ID: {tournament1_id}")
    print(f"Tournament B ID: {tournament2_id}")
    
    if not tournament1_id or not tournament2_id:
        print("❌ Failed to create tournaments")
        return
    
    # Step 4: Clear existing tournament assignments and assign admin to Tournament A
    print("\nStep 4: Assign admin to Tournament A")
    print("-" * 40)
    # First clear any existing assignments
    body = {"tournament_ids": []}
    status, _, _ = make_request("PUT", f"/users/{admin_user_id}", body, superadmin_token)
    print(f"Clear existing assignments: {status}")
    # Then assign to Tournament A only
    if not assign_admin_to_tournament(admin_user_id, tournament1_id, superadmin_token):
        print("❌ Failed to assign admin to tournament")
        return
    
    # Step 5: Superadmin creates courts in both tournaments
    print("\nStep 5: Superadmin creates courts")
    print("-" * 40)
    
    court_a_body = {"name": "Court A1"}
    status, response, _ = make_request("POST", f"/tournaments/{tournament1_id}/courts", court_a_body, superadmin_token)
    print(f"Create court in Tournament A: {status}")
    court_a_id = json.loads(response)["data"]["id"] if status == 200 else None
    
    court_b_body = {"name": "Court B1"}
    status, response, _ = make_request("POST", f"/tournaments/{tournament2_id}/courts", court_b_body, superadmin_token)
    print(f"Create court in Tournament B: {status}")
    court_b_id = json.loads(response)["data"]["id"] if status == 200 else None
    
    if not court_a_id or not court_b_id:
        print("❌ Failed to create courts")
        return
    
    # Step 6: Test LIST courts
    print("\nStep 6: LIST courts - RBAC test")
    print("-" * 40)
    
    # Superadmin should see all courts in Tournament A
    status, response, _ = make_request("GET", f"/tournaments/{tournament1_id}/courts", None, superadmin_token)
    print(f"Superadmin list courts in Tournament A: {status}")
    if status == 200:
        courts = json.loads(response)["data"]["items"]
        print(f"  Total courts visible: {len(courts)}")
    
    # Superadmin should see all courts in Tournament B
    status, response, _ = make_request("GET", f"/tournaments/{tournament2_id}/courts", None, superadmin_token)
    print(f"Superadmin list courts in Tournament B: {status}")
    if status == 200:
        courts = json.loads(response)["data"]["items"]
        print(f"  Total courts visible: {len(courts)}")
    
    # Admin should only see courts from Tournament A
    status, response, _ = make_request("GET", f"/tournaments/{tournament1_id}/courts", None, admin_token)
    print(f"Admin list courts in Tournament A (assigned): {status}")
    if status == 200:
        courts = json.loads(response)["data"]["items"]
        print(f"  Courts visible: {len(courts)}")
    
    
    status, response, _ = make_request("GET", f"/tournaments/{tournament2_id}/courts", None, admin_token)
    print(f"Admin list courts in Tournament B (not assigned): {status}")
    if status == 200:
        courts = json.loads(response)["data"]["items"]
        print(f"  Courts visible: {len(courts)} (should be 0)")
    
    # Step 7: Test GET court by ID
    print("\nStep 7: GET court by ID - RBAC test")
    print("-" * 40)
    
    # Superadmin can get any court
    status, _, _ = make_request("GET", f"/tournaments/{tournament1_id}/courts/{court_a_id}", None, superadmin_token)
    print(f"Superadmin get Court A: {status} (should be 200)")
    
    status, _, _ = make_request("GET", f"/tournaments/{tournament2_id}/courts/{court_b_id}", None, superadmin_token)
    print(f"Superadmin get Court B: {status} (should be 200)")
    
    # Admin can only get court from assigned tournament
    status, _, _ = make_request("GET", f"/tournaments/{tournament1_id}/courts/{court_a_id}", None, admin_token)
    print(f"Admin get Court A (assigned): {status} (should be 200)")
    
    status, _, _ = make_request("GET", f"/tournaments/{tournament2_id}/courts/{court_b_id}", None, admin_token)
    print(f"Admin get Court B (not assigned): {status} (should be 404)")
    
    # Step 8: Test CREATE court
    print("\nStep 8: CREATE court - RBAC test")
    print("-" * 40)
    
    # Admin can create in assigned tournament
    new_court_a = {"name": "Court A2"}
    status, _, _ = make_request("POST", f"/tournaments/{tournament1_id}/courts", new_court_a, admin_token)
    print(f"Admin create court in Tournament A: {status} (should be 200)")
    
    # Admin cannot create in unassigned tournament
    new_court_b = {"name": "Court B2"}
    status, _, _ = make_request("POST", f"/tournaments/{tournament2_id}/courts", new_court_b, admin_token)
    print(f"Admin create court in Tournament B: {status} (should be 403)")
    
    # Step 9: Test UPDATE court
    print("\nStep 9: UPDATE court - RBAC test")
    print("-" * 40)
    
    # Admin can update court in assigned tournament
    update_body = {"name": "Court A1 Updated"}
    status, _, _ = make_request("PUT", f"/tournaments/{tournament1_id}/courts/{court_a_id}", update_body, admin_token)
    print(f"Admin update Court A: {status} (should be 200)")
    
    # Admin cannot update court in unassigned tournament
    status, _, _ = make_request("PUT", f"/tournaments/{tournament2_id}/courts/{court_b_id}", update_body, admin_token)
    print(f"Admin update Court B: {status} (should be 404)")
    
    # Step 10: Test DELETE court
    print("\nStep 10: DELETE court - RBAC test")
    print("-" * 40)
    
    # Admin can delete court in assigned tournament
    status, _, _ = make_request("DELETE", f"/tournaments/{tournament1_id}/courts/{court_a_id}", None, admin_token)
    print(f"Admin delete Court A: {status} (should be 200)")
    
    # Admin cannot delete court in unassigned tournament
    status, _, _ = make_request("DELETE", f"/tournaments/{tournament2_id}/courts/{court_b_id}", None, admin_token)
    print(f"Admin delete Court B: {status} (should be 404)")
    
    # Step 11: Test RESTORE court
    print("\nStep 11: RESTORE court - RBAC test")
    print("-" * 40)
    
    # Admin can restore court in assigned tournament
    status, _, _ = make_request("POST", f"/tournaments/{tournament1_id}/courts/{court_a_id}/restore", None, admin_token)
    print(f"Admin restore Court A: {status} (should be 200)")
    
    # Admin cannot restore court in unassigned tournament
    status, _, _ = make_request("POST", f"/tournaments/{tournament2_id}/courts/{court_b_id}/restore", None, admin_token)
    print(f"Admin restore Court B: {status} (should be 404)")
    
    print("\n" + "="*60)
    print("SMOKE TEST COMPLETE")
    print("="*60 + "\n")

if __name__ == "__main__":
    run_smoke_test()
