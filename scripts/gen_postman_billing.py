#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for Billing Endpoints.
Performs a live smoke test against the API to capture real responses,
then appends to a single Postman v2.1 compatible JSON collection with folder structure.
"""

import os
import json
import urllib.request
import urllib.error
from datetime import datetime

# ==============================================================================
# 1. CONFIGURATION & ENDPOINTS
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Folder Structure: The folder name in Postman collection
FOLDER_NAME = "billing"

# Billing Endpoint Configuration
ENTITY = "billing"
PLAYER_OUTSTANDING_PATH = "/tournaments/{tournament_id}/billing/players/{player_id}/outstanding"
PLAYER_RECEIPTS_PATH = "/tournaments/{tournament_id}/billing/players/{player_id}/receipts"
PLAYER_SUMMARY_PATH = "/tournaments/{tournament_id}/billing/players/{player_id}/summary"
COMMUNITY_OUTSTANDING_PATH = "/tournaments/{tournament_id}/billing/communities/{community_id}/outstanding"
COMMUNITY_RECEIPTS_PATH = "/tournaments/{tournament_id}/billing/communities/{community_id}/receipts"
COMMUNITY_SUMMARY_PATH = "/tournaments/{tournament_id}/billing/communities/{community_id}/summary"

# Test IDs (replace with real test data)
TOURNAMENT_ID = "123e4567-e89b-12d3-a456-426614174000"
PLAYER_ID = "123e4567-e89b-12d3-a456-426614174001"
COMMUNITY_ID = "123e4567-e89b-12d3-a456-426614174002"

# ==============================================================================
# 2. API REQUEST TEMPLATES
# ==============================================================================

def get_request_template(method, url, description, folder_name=FOLDER_NAME):
    """Creates a standard Postman v2.1 request item."""
    return {
        "name": f"{method.upper()} {url}",
        "request": {
            "method": method.upper(),
            "header": [
                {
                    "key": "Content-Type",
                    "value": "application/json"
                },
                {
                    "key": "Authorization",
                    "value": "Bearer {{auth_token}}"
                }
            ],
            "url": {
                "raw": f"{BASE_URL}{url}",
                "host": [BASE_URL.replace("http://", "").replace("https://", "")],
                "path": url.strip("/").split("/"),
                "variable": [
                    {
                        "key": "tournament_id",
                        "value": TOURNAMENT_ID
                    },
                    {
                        "key": "player_id", 
                        "value": PLAYER_ID
                    },
                    {
                        "key": "community_id",
                        "value": COMMUNITY_ID
                    }
                ]
            },
            "description": description
        },
        "response": []
    }

def make_api_request(method, url, token=None):
    """Makes a live API request and returns response data."""
    try:
        req = urllib.request.Request(f"{BASE_URL}{url}")
        req.method = method.upper()
        
        if token:
            req.add_header('Authorization', f'Bearer {token}')
        req.add_header('Content-Type', 'application/json')
        
        with urllib.request.urlopen(req) as response:
            status_code = response.getcode()
            content = response.read().decode('utf-8')
            
            try:
                response_body = json.loads(content)
            except json.JSONDecodeError:
                response_body = content
                
            return {
                "status_code": status_code,
                "body": response_body
            }
    except urllib.error.HTTPError as e:
        return {
            "status_code": e.code,
            "body": e.read().decode('utf-8')
        }
    except Exception as e:
        return {
            "status_code": 0,
            "body": str(e)
        }

# ==============================================================================
# 3. BILLING ENDPOINTS DEFINITION
# ==============================================================================

billing_endpoints = [
    {
        "method": "GET",
        "url": PLAYER_OUTSTANDING_PATH,
        "description": "Get player outstanding payments\n\nRetrieves all outstanding charges for a specific player in a tournament, including registration fees, shuttle deposits, and other unpaid items.",
        "folder": FOLDER_NAME
    },
    {
        "method": "GET", 
        "url": PLAYER_RECEIPTS_PATH,
        "description": "Get player payment receipts\n\nRetrieves all payment receipts for a specific player in a tournament, showing transaction details, payment methods, and timestamps.",
        "folder": FOLDER_NAME
    },
    {
        "method": "GET",
        "url": PLAYER_SUMMARY_PATH,
        "description": "Get player billing summary\n\nProvides a comprehensive billing summary for a specific player, including registration fees, shuttle cock usage, overall balance, and payment status.",
        "folder": FOLDER_NAME
    },
    {
        "method": "GET",
        "url": COMMUNITY_OUTSTANDING_PATH,
        "description": "Get community outstanding payments (paginated)\n\nRetrieves outstanding payment information for all players in a community, with pagination support. Each player's outstanding items and totals are included.",
        "folder": FOLDER_NAME
    },
    {
        "method": "GET",
        "url": COMMUNITY_RECEIPTS_PATH,
        "description": "Get community payment receipts (paginated)\n\nRetrieves payment receipt information for all players in a community, with pagination support. Shows all payment transactions made by community members.",
        "folder": FOLDER_NAME
    },
    {
        "method": "GET",
        "url": COMMUNITY_SUMMARY_PATH,
        "description": "Get community billing summary\n\nProvides a comprehensive billing summary for an entire community, including total registration fees, shuttle deposits, and overall financial status across all players.",
        "folder": FOLDER_NAME
    }
]

# ==============================================================================
# 4. COLLECTION GENERATION
# ==============================================================================

def generate_collection():
    """Generates the complete Postman collection for billing endpoints."""
    
    # Initialize collection structure
    collection = {
        "info": {
            "name": "Badminton Tournament API - Billing",
            "description": "API endpoints for billing and payment management in the badminton tournament system. Includes player and community billing operations with outstanding payments, receipts, and comprehensive summaries.",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [],
        "variable": [
            {
                "key": "base_url",
                "value": BASE_URL,
                "type": "string"
            },
            {
                "key": "auth_token",
                "value": "",
                "type": "string",
                "description": "JWT token obtained from /auth/login endpoint"
            }
        ]
    }
    
    # Create billing folder
    billing_folder = {
        "name": FOLDER_NAME,
        "description": "Billing and payment management endpoints for players and communities",
        "item": []
    }
    
    # Process each endpoint
    for endpoint in billing_endpoints:
        print(f"Processing {endpoint['method']} {endpoint['url']}...")
        
        # Create Postman request item
        request_item = get_request_template(
            endpoint['method'],
            endpoint['url'],
            endpoint['description'],
            endpoint['folder']
        )
        
        # Try to make live API request (optional - may fail without proper auth)
        try:
            token = os.environ.get("AUTH_TOKEN")
            if token:
                live_response = make_api_request(endpoint['method'], endpoint['url'], token)
                request_item["response"] = [{
                    "name": "Live Response",
                    "originalRequest": request_item["request"],
                    "status": "OK" if live_response["status_code"] < 400 else "Error",
                    "code": live_response["status_code"],
                    "body": json.dumps(live_response["body"], indent=2) if isinstance(live_response["body"], (dict, list)) else live_response["body"]
                }]
                print(f"  ✓ Live response captured (status: {live_response['status_code']})")
            else:
                print(f"  ⚠ No AUTH_TOKEN provided, skipping live request")
        except Exception as e:
            print(f"  ⚠ Live request failed: {e}")
        
        billing_folder["item"].append(request_item)
    
    # Add folder to collection
    collection["item"].append(billing_folder)
    
    return collection

def save_collection(collection):
    """Saves the collection to the postman directory."""
    
    # Ensure postman directory exists
    postman_dir = "postman"
    if not os.path.exists(postman_dir):
        os.makedirs(postman_dir)
    
    # Save to file
    output_file = os.path.join(postman_dir, f"{FOLDER_NAME}_collection.json")
    with open(output_file, 'w') as f:
        json.dump(collection, f, indent=2)
    
    print(f"\n✅ Collection saved to: {output_file}")
    
    # Also update the main collection if it exists
    main_collection_file = os.path.join(postman_dir, "api_collection.json")
    if os.path.exists(main_collection_file):
        try:
            with open(main_collection_file, 'r') as f:
                main_collection = json.load(f)
            
            # Find and replace existing billing folder, or add new one
            billing_folder_index = None
            for i, item in enumerate(main_collection["item"]):
                if item.get("name") == FOLDER_NAME:
                    billing_folder_index = i
                    break
            
            if billing_folder_index is not None:
                main_collection["item"][billing_folder_index] = collection["item"][0]
                print(f"✅ Updated existing billing folder in main collection")
            else:
                main_collection["item"].append(collection["item"][0])
                print(f"✅ Added new billing folder to main collection")
            
            # Save updated main collection
            with open(main_collection_file, 'w') as f:
                json.dump(main_collection, f, indent=2)
            
            print(f"✅ Main collection updated: {main_collection_file}")
            
        except Exception as e:
            print(f"⚠ Could not update main collection: {e}")

# ==============================================================================
# 5. MAIN EXECUTION
# ==============================================================================

if __name__ == "__main__":
    print("🚀 Generating Postman Collection for Billing Endpoints...")
    print(f"Base URL: {BASE_URL}")
    print(f"Tournament ID: {TOURNAMENT_ID}")
    print(f"Player ID: {PLAYER_ID}")
    print(f"Community ID: {COMMUNITY_ID}")
    print("-" * 60)
    
    try:
        collection = generate_collection()
        save_collection(collection)
        
        print("\n🎉 Billing collection generation completed!")
        print("\n📋 Available endpoints:")
        for endpoint in billing_endpoints:
            print(f"  • {endpoint['method'].upper()} {endpoint['url']}")
        
    except Exception as e:
        print(f"\n❌ Error generating collection: {e}")
        exit(1)
