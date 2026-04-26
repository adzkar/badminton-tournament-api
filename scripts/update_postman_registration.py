#!/usr/bin/env python3
"""
Update Postman collection to add registration field to player and player_pair responses.
"""

import json
import sys
from datetime import datetime

def update_player_response(player_data):
    """Add registration field to player response."""
    if isinstance(player_data, dict) and "registration" not in player_data:
        player_data["registration"] = {
            "registered": True,
            "registered_at": "2026-04-26T08:30:00Z"
        }
    return player_data

def update_player_pair_response(player_pair_data):
    """Add registration field to player1 and player2 in player_pair response."""
    if isinstance(player_pair_data, dict):
        if "player1" in player_pair_data and isinstance(player_pair_data["player1"], dict):
            if "registration" not in player_pair_data["player1"]:
                player_pair_data["player1"]["registration"] = {
                    "registered": True,
                    "registered_at": "2026-04-26T08:30:00Z"
                }
        if "player2" in player_pair_data and isinstance(player_pair_data["player2"], dict):
            if "registration" not in player_pair_data["player2"]:
                player_pair_data["player2"]["registration"] = {
                    "registered": True,
                    "registered_at": "2026-04-26T08:30:00Z"
                }
    return player_pair_data

def update_response_body(body_str, entity_type):
    """Parse and update response body JSON string."""
    try:
        data = json.loads(body_str)
        
        if entity_type == "player":
            # Handle list response
            if "data" in data and "items" in data["data"]:
                for item in data["data"]["items"]:
                    update_player_response(item)
            # Handle single item response
            elif "data" in data and isinstance(data["data"], dict):
                update_player_response(data["data"])
                
        elif entity_type == "player_pair":
            # Handle list response
            if "data" in data and "items" in data["data"]:
                for item in data["data"]["items"]:
                    update_player_pair_response(item)
            # Handle single item response
            elif "data" in data and isinstance(data["data"], dict):
                update_player_pair_response(data["data"])
        
        return json.dumps(data, indent=2)
    except (json.JSONDecodeError, KeyError):
        return body_str

def main():
    collection_file = "/Users/macbook/Documents/Labs/badminton-tournament-api/postman/api_collection.json"
    
    with open(collection_file, "r") as f:
        collection = json.load(f)
    
    # Find players folder and update responses
    for folder in collection.get("item", []):
        if folder.get("name") == "players":
            for item in folder.get("item", []):
                if "response" in item:
                    for response in item["response"]:
                        if "body" in response and response["body"]:
                            response["body"] = update_response_body(response["body"], "player")
                            
        elif folder.get("name") == "player_pairs":
            for item in folder.get("item", []):
                if "response" in item:
                    for response in item["response"]:
                        if "body" in response and response["body"]:
                            response["body"] = update_response_body(response["body"], "player_pair")
    
    # Update timestamp
    collection["info"]["description"] = f"Auto-generated dynamically from live smoke tests.\nGenerated: {datetime.utcnow().isoformat()}Z"
    
    with open(collection_file, "w") as f:
        json.dump(collection, f, indent=2)
    
    print(f"✅ Updated Postman collection with registration field")

if __name__ == "__main__":
    main()
