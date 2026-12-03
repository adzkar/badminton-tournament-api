#!/usr/bin/env python3
"""
Mini Tournament Simulation Script
Simulates a tournament with:
- 4 communities
- 16 pairs (32 players)
- 4 groups (4 pairs each)
- Top 2 from each group advance to knockout (8 pairs)
- Knockout phase: Quarterfinals → Semifinals → Final
"""

import os
import json
import random
import urllib.request
import urllib.error
from datetime import datetime

# ==============================================================================
# CONFIGURATION
# ==============================================================================

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")

# Superadmin credentials supplied through the environment
SUPERADMIN_CREDENTIALS = {
    "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
    "password": os.environ.get("TEST_LOGIN_PASSWORD", "")
}

# Tournament configuration
NUM_COMMUNITIES = 4
PLAYERS_PER_COMMUNITY = 8  # 4 pairs per community
PAIRS_PER_GROUP = 4
NUM_GROUPS = 4
POINTS_TO_WIN = 30

# ==============================================================================
# API CLIENT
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
# HELPER FUNCTIONS
# ==============================================================================

def generate_random_score(points_to_win):
    """Generate a random winning score for a match."""
    winner_score = points_to_win
    loser_score = random.randint(0, points_to_win - 2)
    return winner_score, loser_score

def extract_token(login_response):
    """Extract token from login response."""
    if isinstance(login_response, dict):
        token = login_response.get("token") or login_response.get("access_token")
        if not token and "data" in login_response:
            data = login_response["data"]
            if isinstance(data, dict):
                token = data.get("token") or data.get("access_token")
        return token
    return None

# ==============================================================================
# MAIN SIMULATION
# ==============================================================================

def main():
    print("=" * 80)
    print("🏸 MINI TOURNAMENT SIMULATION")
    print("=" * 80)
    
    # Step 1: Login as superadmin
    print("\n📝 Step 1: Logging in as superadmin...")
    status, login_response = make_http_call(
        "POST", 
        "/auth/login", 
        body=SUPERADMIN_CREDENTIALS
    )
    
    if status not in (200, 201):
        print(f"❌ Login failed! Status: {status}, Response: {login_response}")
        return
    
    token = extract_token(login_response)
    if not token:
        print("❌ Could not extract token from login response!")
        return
    
    print(f"✅ Logged in successfully")
    
    # Step 2: Create tournament first (required for communities)
    print("\n📝 Step 2: Creating tournament...")
    status, response = make_http_call(
        "POST",
        "/tournaments",
        token=token,
        body={
            "name": "Mini Tournament 2026",
            "description": "Simulated mini tournament"
        }
    )
    
    if status not in (200, 201):
        print(f"❌ Failed to create tournament: {response}")
        return
    
    tournament_id = response.get("id") or response.get("data", {}).get("id")
    print(f"  ✅ Created tournament (ID: {tournament_id})")
    
    # Step 3: Create communities
    print("\n📝 Step 3: Creating communities...")
    communities = []
    for i in range(NUM_COMMUNITIES):
        community_name = f"Nepak {chr(65 + i)}"  # Community A, B, C, D
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/communities",
            token=token,
            body={"name": community_name}
        )
        
        if status in (200, 201):
            community_id = response.get("id") or response.get("data", {}).get("id")
            communities.append({"id": community_id, "name": community_name})
            print(f"  ✅ Created {community_name} (ID: {community_id})")
        else:
            print(f"  ❌ Failed to create {community_name}: {response}")
            return
    
    # Step 4: Create players
    print("\n📝 Step 4: Creating players...")
    players = []
    player_idx = 0
    
    for community in communities:
        for i in range(PLAYERS_PER_COMMUNITY):
            player_name = f"Player {player_idx + 1}"
            status, response = make_http_call(
                "POST",
                f"/tournaments/{tournament_id}/players",
                token=token,
                body={
                    "name": player_name,
                    "community_id": community["id"]
                }
            )
            
            if status in (200, 201):
                player_id = response.get("id") or response.get("data", {}).get("id")
                players.append({
                    "id": player_id,
                    "name": player_name,
                    "community_id": community["id"]
                })
                player_idx += 1
            else:
                print(f"  ❌ Failed to create {player_name}: {response}")
                return
    
    print(f"  ✅ Created {len(players)} players")
    
    # Step 5: Create pairs
    print("\n📝 Step 5: Creating pairs...")
    pairs = []
    
    for i in range(0, len(players), 2):
        player1 = players[i]
        player2 = players[i + 1]
        
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/player_pairs",
            token=token,
            body={
                "player1_id": player1["id"],
                "player2_id": player2["id"],
                "status": "active"
            }
        )
        
        if status in (200, 201):
            pair_id = response.get("id") or response.get("data", {}).get("id")
            pairs.append({
                "id": pair_id,
                "player1_id": player1["id"],
                "player2_id": player2["id"],
                "name": f"Pair {i // 2 + 1}"
            })
        else:
            print(f"  ❌ Failed to create pair: {response}")
            return
    
    print(f"  ✅ Created {len(pairs)} pairs")
    
    # Step 6: Create group phase
    print("\n📝 Step 6: Creating group phase...")
    status, response = make_http_call(
        "POST",
        f"/tournaments/{tournament_id}/phases",
        token=token,
        body={
            "name": "Group Phase",
            "phase_type": "group",
            "sequence": 1
        }
    )
    
    if status not in (200, 201):
        print(f"❌ Failed to create group phase: {response}")
        return
    
    group_phase_id = response.get("id") or response.get("data", {}).get("id")
    print(f"  ✅ Created group phase (ID: {group_phase_id})")
    
    # Step 7: Create groups
    print("\n📝 Step 7: Creating groups...")
    groups = []
    
    for i in range(NUM_GROUPS):
        group_name = f"Group {chr(65 + i)}"  # Group A, B, C, D
        # Assign pairs to this group
        start_idx = i * PAIRS_PER_GROUP
        group_pairs = pairs[start_idx:start_idx + PAIRS_PER_GROUP]
        pair_ids = [p["id"] for p in group_pairs]
        
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/groups",
            token=token,
            body={
                "name": group_name,
                "pair_ids": pair_ids
            }
        )
        
        if status in (200, 201):
            group_id = response.get("id") or response.get("data", {}).get("id")
            groups.append({
                "id": group_id,
                "name": group_name,
                "pair_ids": pair_ids
            })
            print(f"  ✅ Created {group_name} with {len(pair_ids)} pairs")
        else:
            print(f"  ❌ Failed to create {group_name}: {response}")
            return
    
    # Step 8: Create rounds for group phase
    print("\n📝 Step 8: Creating rounds for group phase...")
    status, response = make_http_call(
        "POST",
        f"/phases/{group_phase_id}/rounds",
        token=token,
        body={
            "name": "Group Matches",
            "sequence": 1
        }
    )
    
    if status not in (200, 201):
        print(f"❌ Failed to create round: {response}")
        return
    
    round_id = response.get("id") or response.get("data", {}).get("id")
    print(f"  ✅ Created round (ID: {round_id})")
    
    # Step 9: Create group matches
    print("\n📝 Step 9: Creating group matches...")
    matches = []
    
    for group in groups:
        pair_ids = group["pair_ids"]
        # Create all combinations of pairs (round-robin)
        for i in range(len(pair_ids)):
            for j in range(i + 1, len(pair_ids)):
                status, response = make_http_call(
                    "POST",
                    f"/tournaments/{tournament_id}/matches",
                    token=token,
                    body={
                        "round_id": round_id,
                        "pair_a_id": pair_ids[i],
                        "pair_b_id": pair_ids[j],
                        "points_to_win": POINTS_TO_WIN
                    }
                )
                
                if status in (200, 201):
                    match_id = response.get("id") or response.get("data", {}).get("id")
                    matches.append({
                        "id": match_id,
                        "group": group["name"],
                        "pair_a_id": pair_ids[i],
                        "pair_b_id": pair_ids[j]
                    })
                else:
                    print(f"  ❌ Failed to create match: {response}")
                    return
    
    print(f"  ✅ Created {len(matches)} group matches")
    
    # Step 10: Simulate group matches
    print("\n📝 Step 10: Simulating group matches...")
    for match in matches:
        winner_score, loser_score = generate_random_score(POINTS_TO_WIN)
        
        # Randomly decide which pair wins
        if random.random() < 0.5:
            score_a, score_b = winner_score, loser_score
            winner_id = match["pair_a_id"]
        else:
            score_a, score_b = loser_score, winner_score
            winner_id = match["pair_b_id"]
        
        # Start the match first
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/start",
            token=token
        )
        
        if status not in (200, 201):
            print(f"  ❌ Failed to start match: {response}")
            return
        
        # Then complete the match
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/complete",
            token=token,
            body={
                "winner_id": winner_id
            }
        )
        
        if status in (200, 201):
            print(f"  ✅ {match['group']}: Match completed ({score_a}-{score_b})")
        else:
            print(f"  ❌ Failed to complete match: {response}")
            return
    
    # Step 11: Compute group standings locally from match results
    print("\n📝 Step 11: Computing group standings...")
    advancing_pairs = []
    
    # Track wins for each pair in each group
    group_wins = {group["name"]: {} for group in groups}
    
    for match in matches:
        group_name = match["group"]
        pair_a_id = match["pair_a_id"]
        pair_b_id = match["pair_b_id"]
        
        # Initialize if not exists
        if pair_a_id not in group_wins[group_name]:
            group_wins[group_name][pair_a_id] = 0
        if pair_b_id not in group_wins[group_name]:
            group_wins[group_name][pair_b_id] = 0
        
        # We need to know who won - we can check the match status
        # For simplicity, let's re-fetch the match to get the winner
        status, response = make_http_call(
            "GET",
            f"/tournaments/{tournament_id}/matches/{match['id']}",
            token=token
        )
        
        if status == 200:
            match_data = response.get("data", response)
            winner_id = match_data.get("winner_id")
            if winner_id:
                group_wins[group_name][winner_id] = group_wins[group_name].get(winner_id, 0) + 1
    
    # Get top 2 from each group
    for group in groups:
        group_name = group["name"]
        wins = group_wins[group_name]
        
        # Sort by wins (descending)
        sorted_pairs = sorted(wins.items(), key=lambda x: x[1], reverse=True)
        
        # Take top 2
        for pair_id, wins_count in sorted_pairs[:2]:
            advancing_pairs.append(pair_id)
        
        print(f"  ✅ {group_name}: Top 2 pairs advancing")
    
    print(f"  ✅ Total {len(advancing_pairs)} pairs advancing to knockout")
    
    # Step 12: Create knockout phase
    print("\n📝 Step 12: Creating knockout phase...")
    status, response = make_http_call(
        "POST",
        f"/tournaments/{tournament_id}/phases",
        token=token,
        body={
            "name": "Knockout Phase",
            "phase_type": "knockout",
            "sequence": 2
        }
    )
    
    if status not in (200, 201):
        print(f"❌ Failed to create knockout phase: {response}")
        return
    
    knockout_phase_id = response.get("id") or response.get("data", {}).get("id")
    print(f"  ✅ Created knockout phase (ID: {knockout_phase_id})")
    
    # Step 13: Generate bracket
    print("\n📝 Step 13: Generating knockout bracket...")
    status, response = make_http_call(
        "POST",
        f"/tournaments/{tournament_id}/brackets/generate",
        token=token,
        body={
            "phase_id": knockout_phase_id,
            "rounds": [
                {"name": "Final", "sequence": 3, "match_count": 1},
                {"name": "Semifinal", "sequence": 2, "match_count": 2},
                {"name": "Quarterfinal", "sequence": 1, "match_count": 4}
            ],
            "points_to_win": POINTS_TO_WIN,
            "second_place_slots": 4  # All 4 runner-ups from groups advance
        }
    )
    
    if status not in (200, 201):
        print(f"❌ Failed to generate bracket: {response}")
        return
    
    print(f"  ✅ Bracket generated")
    
    # Step 14: Seed knockout bracket
    print("\n📝 Step 14: Seeding knockout bracket...")
    # Get the knockout rounds
    status, response = make_http_call(
        "GET",
        f"/phases/{knockout_phase_id}/rounds",
        token=token
    )
    
    if status != 200:
        print(f"❌ Failed to get rounds: {response}")
        return

    # Handle different response formats
    rounds_data = []
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                rounds_data = data["items"]
            else:
                rounds_data = data
        elif "items" in response:
            rounds_data = response["items"]
        else:
            rounds_data = response
    else:
        rounds_data = response

    quarterfinal_round = None
    for round_data in rounds_data:
        # Handle both dict and string formats
        if isinstance(round_data, dict):
            round_name = round_data.get("name")
            if round_name == "Quarterfinal":
                quarterfinal_round = round_data
                break
        elif isinstance(round_data, str) and round_data == "Quarterfinal":
            quarterfinal_round = {"name": round_data}
            break
    
    if not quarterfinal_round:
        print("❌ Could not find quarterfinal round")
        return
    
    quarterfinal_round_id = quarterfinal_round["id"]

    # Get matches in quarterfinal round using the matches endpoint with round_id filter
    status, response = make_http_call(
        "GET",
        f"/tournaments/{tournament_id}/matches?round_id={quarterfinal_round_id}",
        token=token
    )
    
    if status != 200:
        print(f"❌ Failed to get quarterfinal matches: {response}")
        return

    # Handle different response formats for matches
    quarterfinal_matches = []
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                quarterfinal_matches = data["items"]
            else:
                quarterfinal_matches = data
        elif "items" in response:
            quarterfinal_matches = response["items"]
        else:
            quarterfinal_matches = response
    else:
        quarterfinal_matches = response
    
    # Seed the advancing pairs into the quarterfinal matches
    # Each match gets 2 pairs (pair_a and pair_b)
    for i, match in enumerate(quarterfinal_matches):
        pair_a_idx = i * 2
        pair_b_idx = i * 2 + 1
        
        if pair_b_idx < len(advancing_pairs):
            pair_a_id = advancing_pairs[pair_a_idx]
            pair_b_id = advancing_pairs[pair_b_idx]
            
            status, response = make_http_call(
                "POST",
                f"/tournaments/{tournament_id}/matches/{match['id']}/seed",
                token=token,
                body={
                    "pair_a_id": pair_a_id,
                    "pair_b_id": pair_b_id
                }
            )

            if status in (200, 201):
                print(f"  ✅ Seeded match {i + 1} with 2 pairs")
            else:
                print(f"  ❌ Failed to seed match {i + 1}: {response}")
                return
    
    print(f"  ✅ Seeded {len(advancing_pairs)} pairs into quarterfinals")

    # Re-fetch quarterfinal matches to get the updated pair IDs
    status, response = make_http_call(
        "GET",
        f"/tournaments/{tournament_id}/matches?round_id={quarterfinal_round_id}",
        token=token
    )

    if status != 200:
        print(f"❌ Failed to re-fetch quarterfinal matches: {response}")
        return

    # Handle response format
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                quarterfinal_matches = data["items"]
            else:
                quarterfinal_matches = data
        elif "items" in response:
            quarterfinal_matches = response["items"]
        else:
            quarterfinal_matches = response
    else:
        quarterfinal_matches = response

    # Step 15: Simulate knockout phase
    print("\n📝 Step 15: Simulating knockout phase...")

    # Simulate quarterfinals
    print("  🏸 Quarterfinals...")
    for match_idx, match in enumerate(quarterfinal_matches):
        # Start the match
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/start",
            token=token
        )

        if status not in (200, 201):
            print(f"    ❌ Failed to start QF{match_idx + 1}: {response}")
            return

        # Complete with random winner
        winner_score, loser_score = generate_random_score(POINTS_TO_WIN)
        if random.random() < 0.5:
            score_a, score_b = winner_score, loser_score
            winner_id = match["pair_a_id"]
        else:
            score_a, score_b = loser_score, winner_score
            winner_id = match["pair_b_id"]

        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/complete",
            token=token,
            body={
                "winner_id": winner_id
            }
        )

        if status in (200, 201):
            print(f"    ✅ QF{match_idx + 1}: ({score_a}-{score_b})")
        else:
            print(f"    ❌ Failed to complete QF{match_idx + 1}: {response}")
            return
    
    # Get semifinal round and matches
    print("  🏸 Semifinals...")
    status, response = make_http_call(
        "GET",
        f"/phases/{knockout_phase_id}/rounds",
        token=token
    )

    if status != 200:
        print(f"❌ Failed to get rounds: {response}")
        return

    # Handle response format
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                rounds_data = data["items"]
            else:
                rounds_data = data
        elif "items" in response:
            rounds_data = response["items"]
        else:
            rounds_data = response
    else:
        rounds_data = response

    semifinal_round = None
    for round_data in rounds_data:
        if isinstance(round_data, dict) and round_data.get("name") == "Semifinal":
            semifinal_round = round_data
            break

    if not semifinal_round:
        print("❌ Could not find semifinal round")
        return

    semifinal_round_id = semifinal_round["id"]

    status, response = make_http_call(
        "GET",
        f"/tournaments/{tournament_id}/matches?round_id={semifinal_round_id}",
        token=token
    )

    if status != 200:
        print(f"❌ Failed to get semifinal matches: {response}")
        return

    # Handle response format
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                semifinal_matches = data["items"]
            else:
                semifinal_matches = data
        elif "items" in response:
            semifinal_matches = response["items"]
        else:
            semifinal_matches = response
    else:
        semifinal_matches = response

    for i, match in enumerate(semifinal_matches):
        # Start the match
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/start",
            token=token
        )

        if status not in (200, 201):
            print(f"    ❌ Failed to start SF{i + 1}: {response}")
            return

        # Complete with random winner
        winner_score, loser_score = generate_random_score(POINTS_TO_WIN)
        if random.random() < 0.5:
            score_a, score_b = winner_score, loser_score
            winner_id = match["pair_a_id"]
        else:
            score_a, score_b = loser_score, winner_score
            winner_id = match["pair_b_id"]

        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{match['id']}/complete",
            token=token,
            body={
                "winner_id": winner_id
            }
        )

        if status in (200, 201):
            print(f"    ✅ SF{i + 1}: ({score_a}-{score_b})")
        else:
            print(f"    ❌ Failed to complete SF{i + 1}: {response}")
            return

    # Get final round and match
    print("  🏸 Final...")
    status, response = make_http_call(
        "GET",
        f"/phases/{knockout_phase_id}/rounds",
        token=token
    )

    if status != 200:
        print(f"❌ Failed to get rounds: {response}")
        return

    # Handle response format
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                rounds_data = data["items"]
            else:
                rounds_data = data
        elif "items" in response:
            rounds_data = response["items"]
        else:
            rounds_data = response
    else:
        rounds_data = response

    final_round = None
    for round_data in rounds_data:
        if isinstance(round_data, dict) and round_data.get("name") == "Final":
            final_round = round_data
            break

    if not final_round:
        print("❌ Could not find final round")
        return

    final_round_id = final_round["id"]

    status, response = make_http_call(
        "GET",
        f"/tournaments/{tournament_id}/matches?round_id={final_round_id}",
        token=token
    )

    if status != 200:
        print(f"❌ Failed to get final match: {response}")
        return

    # Handle response format
    if isinstance(response, dict):
        if "data" in response:
            data = response["data"]
            if isinstance(data, dict) and "items" in data:
                final_matches = data["items"]
            else:
                final_matches = data
        elif "items" in response:
            final_matches = response["items"]
        else:
            final_matches = response
    else:
        final_matches = response

    if final_matches:
        final_match = final_matches[0]

        # Start the match
        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{final_match['id']}/start",
            token=token
        )

        if status not in (200, 201):
            print(f"    ❌ Failed to start Final: {response}")
            return

        # Complete with random winner
        winner_score, loser_score = generate_random_score(POINTS_TO_WIN)
        if random.random() < 0.5:
            score_a, score_b = winner_score, loser_score
            winner_id = final_match["pair_a_id"]
        else:
            score_a, score_b = loser_score, winner_score
            winner_id = final_match["pair_b_id"]

        status, response = make_http_call(
            "POST",
            f"/tournaments/{tournament_id}/matches/{final_match['id']}/complete",
            token=token,
            body={
                "winner_id": winner_id
            }
        )

        if status in (200, 201):
            print(f"    ✅ Final: ({score_a}-{score_b})")
        else:
            print(f"    ❌ Failed to complete Final: {response}")
            return
    
    print("\n" + "=" * 80)
    print("🏆 TOURNAMENT SIMULATION COMPLETE!")
    print("=" * 80)
    print(f"\n📊 Summary:")
    print(f"  - Communities: {NUM_COMMUNITIES}")
    print(f"  - Players: {len(players)}")
    print(f"  - Pairs: {len(pairs)}")
    print(f"  - Groups: {NUM_GROUPS}")
    print(f"  - Group matches: {len(matches)}")
    print(f"  - Advancing pairs: {len(advancing_pairs)}")
    print(f"  - Points to win: {POINTS_TO_WIN}")
    print(f"\n🎉 We have a champion!")

if __name__ == "__main__":
    main()
