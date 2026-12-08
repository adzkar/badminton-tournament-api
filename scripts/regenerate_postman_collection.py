#!/usr/bin/env python3
"""
Regenerate postman/api_collection.json deterministically from live smoke tests.

The runner resets the tracked collection to a minimal skeleton, authenticates once
when TEST_AUTH_TOKEN is not already supplied, runs every real generator in a stable
order, and finishes with the local collection validator. Generators create their
own disposable fixtures; the target API must therefore be a disposable/test
environment, never production. Fixture setup creates tournaments, so a full run
requires a superadmin account/token. Supplying TEST_LOGIN_EMAIL and
TEST_LOGIN_PASSWORD also lets the auth generator capture a truthful live login
success example; token-only runs omit that one example instead of fabricating it.
TEST_CREATED_USER_PASSWORD is an optional override for the disposable created-user
fixture password.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, ".."))
COLLECTION_PATH = os.path.join(REPO_ROOT, "postman", "api_collection.json")
VALIDATOR_PATH = os.path.join(SCRIPT_DIR, "validate_postman_collection.py")

GENERATORS = [
    "gen_postman_auth.py",
    "gen_postman_users.py",
    "gen_postman_roles.py",
    "gen_postman_transaction_types.py",
    "gen_postman_tournaments.py",
    "gen_postman_communities.py",
    "gen_postman_courts_collection.py",
    "gen_postman_players.py",
    "gen_postman_player_pairs.py",
    "gen_postman_groups.py",
    "gen_postman_phases.py",
    "gen_postman_rounds.py",
    "gen_postman_matches.py",
    "gen_postman_brackets.py",
    "gen_postman_group_standings.py",
    "gen_postman_second_place_rankings.py",
    "gen_postman_player_registrations.py",
    "gen_postman_transactions.py",
    "gen_postman_prize_ranks.py",
    "gen_postman_prize_configs.py",
    "gen_postman_billing.py",
    "gen_postman_public.py",
]


def write_base_collection(base_url):
    """Write the minimal collection skeleton that generators append folders into."""
    collection = {
        "info": {
            "name": "Badminton Tournament API",
            "description": (
                "Auto-generated dynamically from live smoke tests.\n"
                "Examples are captured from disposable fixtures."
            ),
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "variable": [
            {"key": "base_url", "value": base_url, "type": "string"},
            {"key": "token", "value": "", "type": "string"},
            {"key": "test_login_email", "value": "", "type": "string"},
            {"key": "test_login_password", "value": "", "type": "string"},
            {"key": "test_created_user_password", "value": "", "type": "string"},
            {"key": "user_id", "value": "", "type": "string"},
            {"key": "transaction_type_id", "value": "", "type": "string"},
            {"key": "tournament_id", "value": "", "type": "string"},
            {"key": "community_id", "value": "", "type": "string"},
            {"key": "court_id", "value": "", "type": "string"},
            {"key": "player_id", "value": "", "type": "string"},
            {"key": "player1_id", "value": "", "type": "string"},
            {"key": "player2_id", "value": "", "type": "string"},
            {"key": "player_pair_id", "value": "", "type": "string"},
            {"key": "pair_id", "value": "", "type": "string"},
            {"key": "pair_a_id", "value": "", "type": "string"},
            {"key": "pair_b_id", "value": "", "type": "string"},
            {"key": "group_id", "value": "", "type": "string"},
            {"key": "phase_id", "value": "", "type": "string"},
            {"key": "round_id", "value": "", "type": "string"},
            {"key": "match_id", "value": "", "type": "string"},
            {"key": "transaction_id", "value": "", "type": "string"},
            {"key": "prize_rank_id", "value": "", "type": "string"},
            {"key": "prize_config_id", "value": "", "type": "string"},
            {"key": "search_term", "value": "", "type": "string"},
        ],
        "item": [],
    }
    os.makedirs(os.path.dirname(COLLECTION_PATH), exist_ok=True)
    with open(COLLECTION_PATH, "w", encoding="utf-8") as collection_file:
        json.dump(collection, collection_file, indent=2)


def read_collection_backup():
    """Read the current tracked collection bytes before a destructive regeneration."""
    if not os.path.exists(COLLECTION_PATH):
        return None
    with open(COLLECTION_PATH, "rb") as collection_file:
        return collection_file.read()


def restore_collection_backup(backup):
    """Restore the pre-run collection after a failed regeneration."""
    if backup is None:
        if os.path.exists(COLLECTION_PATH):
            os.remove(COLLECTION_PATH)
        print("♻️ Removed the partial collection because no pre-run collection existed")
        return
    with open(COLLECTION_PATH, "wb") as collection_file:
        collection_file.write(backup)
    print("♻️ Restored the pre-run collection after regeneration failure")


def login(base_url, email, password):
    body = json.dumps({"email": email, "password": password}).encode("utf-8")
    request = urllib.request.Request(
        f"{base_url}/auth/login",
        data=body,
        method="POST",
        headers={"Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request) as response:
            payload = json.loads(response.read().decode("utf-8") or "{}")
    except (urllib.error.URLError, urllib.error.HTTPError, json.JSONDecodeError) as error:
        print(f"❌ Unable to authenticate for collection regeneration: {error}")
        return None
    token = payload.get("data", {}).get("token") if isinstance(payload, dict) else None
    if not token:
        print("❌ Login succeeded but data.token was missing")
    return token


def main():
    base_url = os.environ.get("BASE_URL", "http://localhost:3000")
    print(f"♻️ Regenerating Postman collection against {base_url}")
    print("⚠️ Target API must be a disposable/test environment; generators create fixture data.")

    token = os.environ.get("TEST_AUTH_TOKEN")
    if not token:
        email = os.environ.get("TEST_LOGIN_EMAIL", "")
        password = os.environ.get("TEST_LOGIN_PASSWORD", "")
        if not email or not password:
            print("❌ Set TEST_AUTH_TOKEN or both TEST_LOGIN_EMAIL and TEST_LOGIN_PASSWORD.")
            return 1
        print("🔑 Authenticating once for protected generator setup...")
        token = login(base_url, email, password)
        if not token:
            return 1
    else:
        print("🔑 Using pre-authenticated TEST_AUTH_TOKEN for protected generator setup.")

    collection_base_url = os.environ.get("POSTMAN_COLLECTION_BASE_URL", "http://localhost:3000")
    collection_backup = read_collection_backup()
    try:
        write_base_collection(collection_base_url)
    except (OSError, TypeError, ValueError) as error:
        print(f"❌ Failed to write the base collection skeleton: {error}")
        restore_collection_backup(collection_backup)
        return 1

    env = os.environ.copy()
    env["BASE_URL"] = base_url
    env["TEST_AUTH_TOKEN"] = token

    for generator in GENERATORS:
        path = os.path.join(SCRIPT_DIR, generator)
        print(f"\n===== {generator} =====")
        result = subprocess.run([sys.executable, path], cwd=SCRIPT_DIR, env=env)
        if result.returncode != 0:
            print(f"❌ Generator failed: {generator} (exit {result.returncode})")
            restore_collection_backup(collection_backup)
            return result.returncode

    print("\n===== validate_postman_collection.py =====")
    result = subprocess.run([sys.executable, VALIDATOR_PATH], cwd=SCRIPT_DIR, env=env)
    if result.returncode != 0:
        print("❌ Collection validation failed")
        restore_collection_backup(collection_backup)
        return result.returncode

    print(f"\n✅ Collection regenerated and validated: {COLLECTION_PATH}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
