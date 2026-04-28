#!/usr/bin/env python3
"""
Remove the old player_pairs folder from Postman collection.
"""

import json
import os

def remove_player_pairs_folder():
    """Remove the old player_pairs folder from the Postman collection."""
    
    # Path to the Postman collection
    collection_file = os.path.join(os.path.dirname(__file__), "..", "postman", "api_collection.json")
    
    if not os.path.exists(collection_file):
        print("❌ Postman collection file not found!")
        return False
    
    # Load the collection
    with open(collection_file, "r") as f:
        collection = json.load(f)
    
    # Find and remove the player_pairs folder
    original_count = len(collection.get("item", []))
    collection["item"] = [item for item in collection.get("item", []) if item.get("name") != "player_pairs"]
    new_count = len(collection.get("item", []))
    
    if original_count == new_count:
        print("ℹ️ No player_pairs folder found to remove.")
        return True
    
    # Save the updated collection
    with open(collection_file, "w") as f:
        json.dump(collection, f, indent=2)
    
    print(f"✅ Removed player_pairs folder from Postman collection.")
    print(f"📄 Collection updated: {collection_file}")
    return True

if __name__ == "__main__":
    remove_player_pairs_folder()
