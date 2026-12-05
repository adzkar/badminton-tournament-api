#!/usr/bin/env python3
"""
Validate postman/api_collection.json against the canonical endpoint-policy matrix.

The validator is deliberately local and dependency-free. It checks router/matrix
synchronization, route coverage, stale or unknown paths, path-variable names,
public/protected Authorization policy in primary and saved original requests,
collection variables, status-compatibility drift, error-example envelopes,
minimized public response keys, operator created_by redaction, duplicate
requests, and common secret leakage patterns. It does not contact the API.
"""

import json
import os
import re
import sys
from collections import defaultdict

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, ".."))
MATRIX_PATH = os.path.join(REPO_ROOT, "docs", "endpoint_policy_matrix.md")
ROUTER_PATH = os.path.join(REPO_ROOT, "src", "api", "router.rs")
COLLECTION_PATH = os.path.join(REPO_ROOT, "postman", "api_collection.json")

UUID_RE = re.compile(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
JWT_RE = re.compile(r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\b")
POSTMAN_VAR_RE = re.compile(r"\{\{([^{}]+)\}\}")
MATRIX_VAR_RE = re.compile(r"\{[^{}/]+\}")
FIXED_UNAUTHENTICATED = {
    "/",
    "/auth/login",
    "/auth/register",
    "/auth/logout",
    "/health",
    "/health/live",
    "/health/ready",
}
HEALTH_PATHS = {"/health", "/health/live", "/health/ready"}
REDACTED_OPERATOR_ID = "00000000-0000-0000-0000-000000000000"
RESOURCE_ID_VARIABLES = {
    "users": "user_id",
    "transaction-types": "transaction_type_id",
    "tournaments": "tournament_id",
    "communities": "community_id",
    "courts": "court_id",
    "groups": "group_id",
    "phases": "phase_id",
    "rounds": "round_id",
    "players": "player_id",
    "player-pairs": "player_pair_id",
    "matches": "match_id",
    "transactions": "transaction_id",
    "prize-ranks": "prize_rank_id",
}
PUBLIC_FORBIDDEN_KEYS = {
    "phone",
    "notes",
    "created_at",
    "updated_at",
    "deleted_at",
    "created_by",
    "registered_by",
    "device_info",
    "walkover_reason",
    "registration_fee",
    "shuttle_deposit",
    "shuttle_price",
}


def normalize_segment(segment):
    """Normalize matrix single-brace and Postman double-brace path variables."""
    if MATRIX_VAR_RE.fullmatch(segment):
        return "{}"
    if POSTMAN_VAR_RE.fullmatch(segment):
        return "{}"
    if UUID_RE.fullmatch(segment) or segment.isdigit():
        return "{}"
    return segment


def normalize_path(path):
    segments = [segment for segment in path.split("/") if segment]
    if not segments:
        return "/"
    return "/" + "/".join(normalize_segment(segment) for segment in segments)


def parse_matrix(path):
    """Return matrix auth flags and raw paths keyed by (method, normalized_path)."""
    pairs = {}
    raw_paths = {}
    in_table = False
    with open(path, "r", encoding="utf-8") as matrix_file:
        for line in matrix_file:
            if line.startswith("| Method(s) | Path |"):
                in_table = True
                continue
            if not in_table:
                continue
            if not line.startswith("|"):
                break
            if line.startswith("| ---"):
                continue
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            if len(cells) < 3:
                continue
            methods = [method.strip() for method in cells[0].split(",")]
            raw_path = cells[1].strip("`")
            normalized = normalize_path(raw_path)
            auth = cells[2].strip().lower()
            for method in methods:
                pairs[(method, normalized)] = auth
                raw_paths[(method, normalized)] = raw_path
    return pairs, raw_paths


def parse_router(path):
    """Extract simple Axum .route("path", method(...)) pairs from router.rs."""
    with open(path, "r", encoding="utf-8") as router_file:
        source = router_file.read()
    pairs = set()
    pattern = re.compile(r"\.route\(\s*\"([^\"]+)\"\s*,\s*(get|post|put|delete|patch)\s*\(", re.S)
    for match in pattern.finditer(source):
        normalized = normalize_path(match.group(1))
        pairs.add((match.group(2).upper(), normalized))
    return pairs


def iter_collection_requests(collection):
    """Yield (folder, item, request) tuples for every request in the collection."""
    def walk(items, folder_name):
        for item in items:
            if "request" in item:
                yield folder_name, item, item["request"]
            if "item" in item:
                yield from walk(item["item"], item.get("name", folder_name))

    yield from walk(collection.get("item", []), "<root>")


def request_path(request):
    url = request.get("url", {})
    segments = url.get("path")
    if isinstance(segments, list):
        raw_path = "/" + "/".join(str(segment) for segment in segments if str(segment))
    else:
        raw = url.get("raw", "") if isinstance(url, dict) else ""
        raw = raw.replace("{{base_url}}", "").split("?", 1)[0]
        raw_path = raw or "/"
    return raw_path if raw_path.startswith("/") else f"/{raw_path}"


def enabled_headers(request):
    return [
        header
        for header in request.get("header", [])
        if not header.get("disabled", False)
    ]


def query_key(request):
    query = request.get("url", {}).get("query", []) or []
    return tuple(sorted((str(item.get("key", "")), str(item.get("value", ""))) for item in query))


def body_key(request):
    raw = request.get("body", {}).get("raw", "")
    if not raw:
        return ""
    try:
        return json.dumps(json.loads(raw), sort_keys=True)
    except (TypeError, json.JSONDecodeError):
        return raw


def json_body(response):
    body = response.get("body", "")
    if not body:
        return None
    try:
        return json.loads(body)
    except json.JSONDecodeError:
        return None


def iter_keys(value):
    if isinstance(value, dict):
        for key, child in value.items():
            yield key
            yield from iter_keys(child)
    elif isinstance(value, list):
        for child in value:
            yield from iter_keys(child)


def iter_key_values(value):
    if isinstance(value, dict):
        for key, child in value.items():
            yield key, child
            yield from iter_key_values(child)
    elif isinstance(value, list):
        for child in value:
            yield from iter_key_values(child)


def validate_path_variable_names(matrix_raw_path, collection_raw_path, location):
    """Ensure collection path variables are the semantically correct collection variables."""
    variable_errors = []
    matrix_segments = [segment for segment in matrix_raw_path.split("/") if segment]
    collection_segments = [segment for segment in collection_raw_path.split("/") if segment]
    if len(matrix_segments) != len(collection_segments):
        return variable_errors

    for index, matrix_segment in enumerate(matrix_segments):
        if not MATRIX_VAR_RE.fullmatch(matrix_segment):
            continue
        variable_name = matrix_segment.strip("{}")
        if variable_name == "id" and index > 0:
            variable_name = RESOURCE_ID_VARIABLES.get(matrix_segments[index - 1], variable_name)
        if variable_name == "id":
            continue
        expected = "{{" + variable_name + "}}"
        actual = collection_segments[index]
        if actual != expected:
            variable_errors.append(
                f"{location}: path variable segment {actual} should be {expected} for matrix segment {matrix_segment}"
            )
    return variable_errors


def validate_request_surface(request, location, matrix_auth, is_public, enforce_protected_auth=True):
    """Validate URL, path-variable, variable-use, and Authorization hygiene for one request object."""
    surface_errors = []
    used = set()
    raw_path = request_path(request)
    url = request.get("url", {})
    raw_url = url.get("raw", "") if isinstance(url, dict) else ""
    host = url.get("host", []) if isinstance(url, dict) else []
    if not raw_url.startswith("{{base_url}}"):
        surface_errors.append(f"{location}: raw URL does not start with {{{{base_url}}}}: {raw_url}")
    if host != ["{{base_url}}"]:
        surface_errors.append(f"{location}: URL host is not exactly ['{{{{base_url}}}}']: {host}")
    if "http://" in raw_url or "https://" in raw_url:
        surface_errors.append(f"{location}: raw URL contains a hard-coded absolute URL: {raw_url}")

    variable_sources = [raw_url, request.get("body", {}).get("raw", "")]
    variable_sources.append(json.dumps(url.get("query", []) if isinstance(url, dict) else []))
    variable_sources.append(json.dumps(request.get("header", [])))
    for source in variable_sources:
        for variable in POSTMAN_VAR_RE.findall(source):
            used.add(variable)

    for segment in [segment for segment in raw_path.split("/") if segment]:
        if UUID_RE.fullmatch(segment) or segment.isdigit():
            surface_errors.append(f"{location}: concrete ID segment should be a collection variable: {segment}")
        if "_" in segment and not POSTMAN_VAR_RE.fullmatch(segment):
            surface_errors.append(f"{location}: stale underscore path segment: {segment}")

    headers = enabled_headers(request)
    auth_headers = [header for header in headers if header.get("key", "").lower() == "authorization"]
    if is_public and auth_headers:
        surface_errors.append(f"{location}: public route carries an Authorization header")
    if enforce_protected_auth and matrix_auth == "yes" and not auth_headers:
        surface_errors.append(f"{location}: protected route is missing Authorization header")
    for header in auth_headers:
        if header.get("value") != "Bearer {{token}}":
            surface_errors.append(f"{location}: Authorization value is not exactly 'Bearer {{{{token}}}}'")

    return surface_errors, used


def main():
    errors = []
    warnings = []

    matrix_pairs, matrix_raw_paths = parse_matrix(MATRIX_PATH)
    if len(matrix_pairs) != 121:
        errors.append(f"canonical matrix parses to {len(matrix_pairs)} pairs, expected 121")

    router_pairs = parse_router(ROUTER_PATH)
    router_missing_from_matrix = sorted(router_pairs - set(matrix_pairs))
    matrix_missing_from_router = sorted(set(matrix_pairs) - router_pairs)
    if router_missing_from_matrix:
        errors.append(
            "router pairs missing from canonical matrix: "
            + ", ".join(f"{method} {path}" for method, path in router_missing_from_matrix)
        )
    if matrix_missing_from_router:
        errors.append(
            "canonical matrix pairs not mounted by router.rs: "
            + ", ".join(f"{method} {path}" for method, path in matrix_missing_from_router)
        )

    with open(COLLECTION_PATH, "r", encoding="utf-8") as collection_file:
        collection = json.load(collection_file)

    collection_pairs = set()
    exact_requests = defaultdict(list)
    collection_variables = collection.get("variable", [])
    variable_names = set()
    malformed_variable_count = 0
    for variable in collection_variables:
        key = variable.get("key") if isinstance(variable, dict) else None
        if isinstance(key, str):
            variable_names.add(key)
        else:
            malformed_variable_count += 1
    if malformed_variable_count:
        warnings.append(
            f"{malformed_variable_count} collection variable entries lack a string 'key' field"
        )
    used_variables = set()

    public_pairs = {
        pair for pair, auth in matrix_pairs.items()
        if pair[1].startswith("/public") or pair[1] in FIXED_UNAUTHENTICATED
    }

    for folder, item, request in iter_collection_requests(collection):
        method = request.get("method", "").upper()
        raw_path = request_path(request)
        normalized = normalize_path(raw_path)
        pair = (method, normalized)
        location = f"{folder}/{item.get('name', '<unnamed>')}"
        collection_pairs.add(pair)
        exact_requests[(method, normalized, query_key(request), body_key(request))].append(location)

        matrix_auth = matrix_pairs.get(pair)
        is_public = pair in public_pairs or (matrix_auth == "no")
        surface_errors, surface_variables = validate_request_surface(request, location, matrix_auth, is_public)
        errors.extend(surface_errors)
        used_variables.update(surface_variables)
        matrix_raw_path = matrix_raw_paths.get(pair)
        if matrix_raw_path:
            errors.extend(validate_path_variable_names(matrix_raw_path, raw_path, location))

        for event in item.get("event", []) if isinstance(item.get("event", []), list) else []:
            script = "\n".join(event.get("script", {}).get("exec", []))
            if "pm.response.code === 201" in script or "pm.response.code === 204" in script:
                errors.append(f"{location}: extraction script accepts stale 201/204 success statuses")

        if not isinstance(item.get("event", []), list) and "event" in item:
            errors.append(f"{location}: item event must be an array")

        for response in item.get("response", []) or []:
            code = response.get("code")
            original = response.get("originalRequest")
            if isinstance(original, dict) and original:
                original_method = original.get("method", "").upper()
                original_normalized = normalize_path(request_path(original))
                original_pair = (original_method, original_normalized)
                original_location = f"{location} response '{response.get('name')}' originalRequest"
                if original_pair != pair:
                    errors.append(
                        f"{original_location}: method/path {original_method} {original_normalized} does not match parent request {method} {normalized}"
                    )
                original_errors, original_variables = validate_request_surface(
                    original, original_location, matrix_auth, is_public, enforce_protected_auth=False
                )
                errors.extend(original_errors)
                used_variables.update(original_variables)
            if code in (201, 204):
                errors.append(f"{location}: stale success example {response.get('name')} uses HTTP {code}")
            parsed = json_body(response)
            if parsed is not None:
                unredacted_creators = sorted(
                    value
                    for key, value in iter_key_values(parsed)
                    if key == "created_by"
                    and isinstance(value, str)
                    and UUID_RE.fullmatch(value)
                    and value != REDACTED_OPERATOR_ID
                )
                if unredacted_creators:
                    errors.append(
                        f"{location}: example '{response.get('name')}' contains an unredacted operator created_by identifier"
                    )
            if (
                isinstance(code, int)
                and 200 <= code < 300
                and normalized.startswith("/public")
                and parsed is not None
            ):
                forbidden = sorted(PUBLIC_FORBIDDEN_KEYS & set(iter_keys(parsed)))
                if forbidden:
                    errors.append(
                        f"{location}: public success example '{response.get('name')}' exposes forbidden minimized-surface keys: "
                        + ", ".join(forbidden)
                    )
            if isinstance(code, int) and code >= 400 and normalized not in HEALTH_PATHS:
                if parsed is not None and not (isinstance(parsed, dict) and "message" in parsed and "error" in parsed):
                    errors.append(
                        f"{location}: error example '{response.get('name')}' does not use the message/error envelope"
                    )
                if parsed is None and response.get("body"):
                    warnings.append(
                        f"{location}: error example '{response.get('name')}' has a non-JSON body; verify this is intentional"
                    )

    missing = sorted(matrix_pairs.keys() - collection_pairs)
    extra = sorted(collection_pairs - matrix_pairs.keys())
    if missing:
        errors.append(f"missing {len(missing)} canonical route pairs: " + ", ".join(f"{m} {p}" for m, p in missing))
    if extra:
        errors.append(f"collection contains {len(extra)} non-canonical route pairs: " + ", ".join(f"{m} {p}" for m, p in extra))

    undefined = sorted(used_variables - variable_names)
    if undefined:
        errors.append("collection variables used but not defined: " + ", ".join(undefined))

    unused = sorted(variable_names - used_variables)
    if unused:
        warnings.append("collection variables defined but not used: " + ", ".join(unused))

    duplicates = {
        key: locations for key, locations in exact_requests.items() if len(locations) > 1
    }
    for key, locations in sorted(duplicates.items()):
        method, path, query, _body = key
        errors.append(
            f"duplicate exact request {method} {path} query={list(query)} at: " + ", ".join(locations)
        )

    serialized = json.dumps(collection)
    if JWT_RE.search(serialized):
        errors.append("collection contains a JWT-like bearer token")
    if "Bearer eyJ" in serialized:
        errors.append("collection contains a raw bearer token header")

    public_covered = len(public_pairs & collection_pairs)
    print(f"router_pairs={len(router_pairs)} matrix_pairs={len(matrix_pairs)} collection_pairs={len(collection_pairs)}")
    print(f"public_pairs={len(public_pairs)} public_covered={public_covered}")
    print(f"missing_pairs={len(missing)} extra_pairs={len(extra)} duplicate_exact_requests={len(duplicates)}")

    for warning in warnings:
        print(f"WARNING: {warning}")
    for error in errors:
        print(f"ERROR: {error}")

    if errors:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
