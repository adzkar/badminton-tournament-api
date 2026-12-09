#!/usr/bin/env python3
"""
Dynamic Postman Collection Generator for tournament prize configurations.

Performs a live smoke test against a disposable tournament, then adds or replaces
the `prize-configs` folder in postman/api_collection.json with the captured
responses.
"""

import json
import os
import sys

from postman_smoke_fixture import (
    FixtureError,
    create_tournament,
    make_http_call,
    require_status,
    response_data,
)

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")
FOLDER_NAME = "prize-configs"
COLLECTION_PATH = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "postman", "api_collection.json"
)
NOT_FOUND_EXAMPLE_ID = "00000000-0000-0000-0000-000000000000"

CREATE_BODY = {"rank": 1, "amount": 3000000, "max_pairs": 1}
CREATE_BODY_BAD_REQUEST = {"rank": 0, "amount": 3000000, "max_pairs": 1}
UPDATE_BODY = {"amount": 3500000, "max_pairs": 2}


def get_token():
    token = os.environ.get("TEST_AUTH_TOKEN")
    if token:
        return token
    credentials = {
        "email": os.environ.get("TEST_LOGIN_EMAIL", ""),
        "password": os.environ.get("TEST_LOGIN_PASSWORD", ""),
    }
    status, response = make_http_call(BASE_URL, "POST", "/auth/login", body=credentials)
    require_status(200, status, response, "login")
    return response_data(response, "login")["token"]


def capture(token, expected, method, path, body=None):
    status, response = make_http_call(BASE_URL, method, path, token, body)
    return require_status(expected, status, response, f"{method} {path}")


def smoke_test():
    token = get_token()
    tournament_id = create_tournament(BASE_URL, token, "Postman Prize Configs")
    base = f"/tournaments/{tournament_id}/{FOLDER_NAME}"
    examples = {}

    examples["create"] = capture(token, 200, "POST", base, CREATE_BODY)
    item = f"{base}/{response_data(examples['create'], 'create prize config')['id']}"
    examples["bad_request"] = capture(token, 400, "POST", base, CREATE_BODY_BAD_REQUEST)
    examples["conflict"] = capture(token, 409, "POST", base, CREATE_BODY)
    examples["list"] = capture(token, 200, "GET", base)
    examples["get"] = capture(token, 200, "GET", item)
    examples["not_found"] = capture(token, 404, "GET", f"{base}/{NOT_FOUND_EXAMPLE_ID}")
    examples["update"] = capture(token, 200, "PUT", item, UPDATE_BODY)
    examples["delete"] = capture(token, 200, "DELETE", item)
    examples["list_deleted"] = capture(token, 200, "GET", f"{base}?include_deleted=true")
    examples["restore"] = capture(token, 200, "POST", f"{item}/restore")
    return examples


def build_request(method, suffix="", body=None, query=None):
    path = f"/tournaments/{{{{tournament_id}}}}/{FOLDER_NAME}{suffix}"
    url = {
        "raw": f"{{{{base_url}}}}{path}",
        "host": ["{{base_url}}"],
        "path": [segment for segment in path.split("/") if segment],
    }
    if query:
        url["raw"] += "?" + "&".join(f"{key}={value}" for key, value in query.items())
        url["query"] = [{"key": key, "value": value} for key, value in query.items()]
    request = {
        "method": method,
        "header": [
            {"key": "Content-Type", "value": "application/json"},
            {"key": "Authorization", "value": "Bearer {{token}}"},
        ],
        "url": url,
    }
    if body:
        request["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    return request


def build_response(status, code, body, request):
    return {
        "name": f"{code} {status}",
        "originalRequest": request,
        "status": status,
        "code": code,
        "_postman_previewlanguage": "json",
        "header": [{"key": "Content-Type", "value": "application/json"}],
        "body": json.dumps(body, indent=2),
    }


def id_extraction_script(expression):
    return {
        "listen": "test",
        "script": {
            "type": "text/javascript",
            "exec": [
                "if (pm.response.code === 200) {",
                f"    const id = {expression};",
                "    if (id) {",
                "        pm.collectionVariables.set('prize_config_id', id);",
                "    }",
                "}",
            ],
        },
    }


def build_folder(examples):
    def item(name, request, responses, script=None):
        entry = {"name": name, "request": request, "response": responses}
        if script:
            entry["event"] = [id_extraction_script(script)]
        return entry

    def ok(key, request):
        return build_response("OK", 200, examples[key], request)

    by_id = "/{{prize_config_id}}"
    list_request = build_request("GET")
    list_deleted = build_request("GET", query={"include_deleted": "true"})
    create = build_request("POST", body=CREATE_BODY)
    create_bad = build_request("POST", body=CREATE_BODY_BAD_REQUEST)
    get = build_request("GET", by_id)
    update = build_request("PUT", by_id, body=UPDATE_BODY)
    delete = build_request("DELETE", by_id)
    restore = build_request("POST", f"{by_id}/restore")

    # The list response is a plain array ordered by rank, not a paginated object.
    return {
        "name": FOLDER_NAME,
        "item": [
            item("List Prize Configs (Default)", list_request, [ok("list", list_request)],
                 "pm.response.json().data[0]?.id"),
            item("List Prize Configs (Include Deleted)", list_deleted,
                 [ok("list_deleted", list_deleted)]),
            item("Create Prize Config", create, [
                ok("create", create),
                build_response("Bad Request", 400, examples["bad_request"], create_bad),
                build_response("Conflict", 409, examples["conflict"], create),
            ], "pm.response.json().data.id"),
            item("Get Prize Config by ID", get, [
                ok("get", get),
                build_response("Not Found", 404, examples["not_found"], get),
            ]),
            item("Update Prize Config", update, [ok("update", update)]),
            item("Delete Prize Config", delete, [ok("delete", delete)]),
            item("Restore Prize Config", restore, [ok("restore", restore)]),
        ],
    }


def load_or_create_collection():
    if os.path.exists(COLLECTION_PATH):
        with open(COLLECTION_PATH, "r", encoding="utf-8") as collection_file:
            return json.load(collection_file)
    os.makedirs(os.path.dirname(COLLECTION_PATH), exist_ok=True)
    return {
        "info": {
            "name": "Badminton Tournament API",
            "description": (
                "Auto-generated dynamically from live smoke tests.\n"
                "Examples are captured from disposable fixtures."
            ),
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "variable": [],
        "item": [],
    }


def main():
    try:
        examples = smoke_test()
    except FixtureError as error:
        print(f"❌ {error}")
        return 1

    collection = load_or_create_collection()
    existing = {variable["key"] for variable in collection.setdefault("variable", [])}
    for key in ("base_url", "token", "tournament_id", "prize_config_id"):
        if key not in existing:
            value = BASE_URL if key == "base_url" else ""
            collection["variable"].append({"key": key, "value": value, "type": "string"})

    folders = collection["item"]
    folder = build_folder(examples)
    index = next((i for i, f in enumerate(folders) if f.get("name") == FOLDER_NAME), None)
    if index is None:
        folders.append(folder)
    else:
        folders[index] = folder

    with open(COLLECTION_PATH, "w", encoding="utf-8") as collection_file:
        json.dump(collection, collection_file, indent=2)

    print(f"📄 Folder '{FOLDER_NAME}' written to {COLLECTION_PATH}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
