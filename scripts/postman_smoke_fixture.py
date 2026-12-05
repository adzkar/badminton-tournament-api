#!/usr/bin/env python3
"""Shared disposable-fixture helpers for Postman smoke-test generators.

The helpers in this module intentionally use only the Python standard library.
They create a fresh tournament plus dependent rows for each generator that needs
rich tournament state, so smoke tests do not mutate pre-existing operator data.
"""

import json
import urllib.error
import urllib.request
import uuid


class FixtureError(RuntimeError):
    """Raised when a disposable smoke-test fixture cannot be created."""


def make_http_call(base_url, method, path, token=None, body=None):
    """Make one JSON HTTP call and return a `(status, decoded_body)` tuple."""
    url = f"{base_url}{path}"
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"

    req = urllib.request.Request(url, method=method, headers=headers)
    if body is not None:
        req.data = json.dumps(body).encode("utf-8")

    try:
        with urllib.request.urlopen(req) as response:
            response_body = response.read().decode()
            try:
                return response.status, json.loads(response_body) if response_body else None
            except json.JSONDecodeError:
                return response.status, response_body if response_body else None
    except urllib.error.HTTPError as error:
        response_body = error.read().decode()
        try:
            return error.code, json.loads(response_body) if response_body else None
        except json.JSONDecodeError:
            return error.code, response_body if response_body else None
    except urllib.error.URLError as error:
        raise FixtureError(f"could not connect to {base_url}: {error}") from error


def require_status(expected, actual, response, action):
    """Require an exact HTTP status and return the response when it matches."""
    if actual != expected:
        raise FixtureError(f"{action} failed: expected HTTP {expected}, got {actual}: {response}")
    return response


def response_data(response, action):
    """Extract the object in a standard success envelope's `data` field."""
    data = response.get("data") if isinstance(response, dict) else None
    if not isinstance(data, dict):
        raise FixtureError(f"{action} did not return an object in data: {response}")
    return data


def fetch_operator_user_id(base_url, token):
    """Return the authenticated operator's user ID for redaction without storing profile examples."""
    status, response = make_http_call(base_url, "GET", "/auth/profile", token)
    require_status(200, status, response, "fetch authenticated profile for redaction")
    user_id = response_data(response, "fetch authenticated profile for redaction").get("id")
    if not user_id:
        raise FixtureError(f"authenticated profile did not return data.id: {response}")
    return str(user_id)


def redact_operator_identity(value, operator_user_id, replacement="00000000-0000-0000-0000-000000000000"):
    """Replace the operator's exact user ID throughout a captured JSON-compatible value."""
    if not operator_user_id:
        return value
    return json.loads(json.dumps(value).replace(str(operator_user_id), replacement))


def create_tournament(base_url, token, prefix="Postman Smoke"):
    """Create a fresh disposable tournament and return its ID."""
    unique = uuid.uuid4().hex[:8]
    body = {
        "name": f"{prefix} Tournament {unique}",
        "started_at": "2026-06-15",
        "ended_at": "2026-06-20",
        "registration_fee": 1000,
        "shuttle_deposit": 500,
        "shuttle_price": 100,
        "status": "draft",
    }
    status, response = make_http_call(base_url, "POST", "/tournaments", token, body)
    if status == 403:
        raise FixtureError("create tournament requires a superadmin token for disposable fixture setup")
    require_status(200, status, response, "create tournament")
    tournament_id = response_data(response, "create tournament").get("id")
    if not tournament_id:
        raise FixtureError(f"create tournament did not return data.id: {response}")
    return tournament_id


def create_base_tournament_fixture(base_url, token, prefix="Postman Smoke"):
    """Create a tournament with one community, one court, four players, and two pairs."""
    tournament_id = create_tournament(base_url, token, prefix)
    fixture = {"tournament_id": tournament_id}

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/communities",
        token,
        {"name": f"{prefix} Community"},
    )
    require_status(200, status, response, "create community")
    fixture["community_id"] = response_data(response, "create community").get("id")

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/courts",
        token,
        {"name": "Court 1"},
    )
    require_status(200, status, response, "create court")
    fixture["court_id"] = response_data(response, "create court").get("id")

    player_ids = []
    for index in range(1, 5):
        status, response = make_http_call(
            base_url,
            "POST",
            f"/tournaments/{tournament_id}/players",
            token,
            {
                "community_id": fixture["community_id"],
                "name": f"{prefix} Player {index}",
                "phone": f"+62000{index}",
            },
        )
        require_status(200, status, response, f"create player {index}")
        player_ids.append(response_data(response, f"create player {index}").get("id"))
    fixture["player_ids"] = player_ids
    fixture["player_id"] = player_ids[0]

    pair_ids = []
    for index, (player1_id, player2_id) in enumerate(((player_ids[0], player_ids[1]), (player_ids[2], player_ids[3])), start=1):
        status, response = make_http_call(
            base_url,
            "POST",
            f"/tournaments/{tournament_id}/player-pairs",
            token,
            {
                "player1_id": player1_id,
                "player2_id": player2_id,
                "status": "active",
                "notes": f"{prefix} pair {index}",
            },
        )
        require_status(200, status, response, f"create player pair {index}")
        pair_ids.append(response_data(response, f"create player pair {index}").get("id"))
    fixture["pair_ids"] = pair_ids
    fixture["pair_a_id"] = pair_ids[0]
    fixture["pair_b_id"] = pair_ids[1]
    return fixture


def add_group_structure_fixture(base_url, token, fixture):
    """Add a group, group phase, and round to a base fixture without adding matches."""
    tournament_id = fixture["tournament_id"]

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/groups",
        token,
        {"name": "GA", "pair_ids": fixture["pair_ids"]},
    )
    require_status(200, status, response, "create group")
    fixture["group_id"] = response_data(response, "create group").get("id")

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/phases",
        token,
        {"phase_type": "group", "name": "Group Stage", "sequence": 1},
    )
    require_status(200, status, response, "create group phase")
    fixture["group_phase_id"] = response_data(response, "create group phase").get("id")
    fixture["phase_id"] = fixture["group_phase_id"]

    status, response = make_http_call(
        base_url,
        "POST",
        f"/phases/{fixture['group_phase_id']}/rounds",
        token,
        {"name": "Group Round", "sequence": 1},
    )
    require_status(200, status, response, "create group round")
    fixture["round_id"] = response_data(response, "create group round").get("id")
    return fixture


def add_group_match_fixture(base_url, token, fixture, complete_match=False):
    """Add a group, group phase, round, and seeded match to a base fixture."""
    tournament_id = fixture["tournament_id"]
    add_group_structure_fixture(base_url, token, fixture)

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/matches",
        token,
        {"round_id": fixture["round_id"], "points_to_win": 21},
    )
    require_status(200, status, response, "create group match")
    fixture["match_id"] = response_data(response, "create group match").get("id")

    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/matches/{fixture['match_id']}/seed",
        token,
        {"pair_a_id": fixture["pair_a_id"], "pair_b_id": fixture["pair_b_id"]},
    )
    require_status(200, status, response, "seed group match")

    if complete_match:
        status, response = make_http_call(
            base_url,
            "POST",
            f"/tournaments/{tournament_id}/matches/{fixture['match_id']}/start",
            token,
        )
        require_status(200, status, response, "start group match")
        status, response = make_http_call(
            base_url,
            "POST",
            f"/tournaments/{tournament_id}/matches/{fixture['match_id']}/complete",
            token,
            {
                "winner_id": fixture["pair_a_id"],
                "winner_score": 21,
                "loser_score": 15,
                "shuttles_used": 1,
            },
        )
        require_status(200, status, response, "complete group match")

    return fixture


def add_knockout_phase_fixture(base_url, token, fixture, second_place_slots=1):
    """Add a knockout phase configured with second-place advancement slots."""
    tournament_id = fixture["tournament_id"]
    status, response = make_http_call(
        base_url,
        "POST",
        f"/tournaments/{tournament_id}/phases",
        token,
        {"phase_type": "knockout", "name": "Knockout", "sequence": 2},
    )
    require_status(200, status, response, "create knockout phase")
    knockout_phase_id = response_data(response, "create knockout phase").get("id")
    fixture["knockout_phase_id"] = knockout_phase_id

    status, response = make_http_call(
        base_url,
        "PUT",
        f"/tournaments/{tournament_id}/phases/{knockout_phase_id}",
        token,
        {"second_place_slots": second_place_slots},
    )
    require_status(200, status, response, "configure second-place slots")
    return fixture


def create_rich_tournament_fixture(
    base_url,
    token,
    prefix="Postman Smoke",
    complete_match=False,
    include_knockout=True,
):
    """Create a fresh rich tournament fixture for public/bracket/standings smoke tests."""
    fixture = create_base_tournament_fixture(base_url, token, prefix)
    add_group_match_fixture(base_url, token, fixture, complete_match=complete_match)
    if include_knockout:
        add_knockout_phase_fixture(base_url, token, fixture)
    return fixture


def add_billing_payment_fixture(base_url, token, fixture):
    """Add overpayment transactions for one player so billing examples show credit."""
    tournament_id = fixture["tournament_id"]
    player_id = fixture["player_id"]
    payments = (
        (1, 1200, "registration fee overpayment"),
        (2, 600, "shuttle deposit overpayment"),
    )
    transaction_ids = []
    for transaction_type, amount, notes in payments:
        status, response = make_http_call(
            base_url,
            "POST",
            f"/tournaments/{tournament_id}/transactions",
            token,
            {
                "player_id": player_id,
                "transaction_type": transaction_type,
                "payment_method": "cash",
                "amount": amount,
                "notes": notes,
                "transacted_at": "2026-03-01",
            },
        )
        require_status(200, status, response, f"create billing transaction type {transaction_type}")
        transaction_ids.append(response_data(response, "create billing transaction").get("id"))
    fixture["billing_transaction_ids"] = transaction_ids
    return fixture
