#!/usr/bin/python3
import json
from pathlib import Path
import sys
import time

scope = "synthetic-team-42"
item = {"handle": "item-1", "version": "v1"}
card = {
    "kind": "issue", "title": "synthetic card", "body": "",
    "workflow": {"state": "review", "native": "Second reader", "labels": ["sev-2"]},
    "comments": [], "assignees": [], "reviewHandles": [],
}
mode = Path("scenario").read_text()
linked = mode.startswith("links-")
review = {"handle": "review-opaque", "version": "r-1"}
second = {"handle": "item-2", "version": "v2"}
vectors = json.loads(Path("vectors.json").read_text())
metadata = next(entry["value"] for entry in vectors["content"] if entry["name"] == "snapshot-and-checkout-review")
metadata["title"] = "Private canary"
if mode == "links-snapshots":
    first, latest = metadata["revisions"]
    left, _, right = first["files"]
    first["files"] = [left, right]
    right["source"]["origin"] = {"kind": "snapshot", "handle": "upload-2"}
    right["source"]["patch"] = "@@ -1 +1 @@\n-blue\n+green\n"
    latest["files"][0]["source"]["patch"] = "@@ -1 +1 @@\n-new\n+final\n"
    metadata["threads"][0]["comments"][0]["body"] = "Keep **new** in `one.txt`."
    metadata["threads"][1]["comments"][0]["body"] = "See _original_ snapshot."
    metadata["threads"][1]["resolved"] = True
    metadata["verdicts"] = []
    metadata["status"] = {"lifecycle": "open", "mergeability": "unavailable", "checks": "unavailable"}
duplicates = {
    "links-duplicate-revision": metadata["revisions"],
    "links-duplicate-file": metadata["revisions"][0]["files"],
    "links-duplicate-thread": metadata["threads"],
    "links-duplicate-comment": metadata["threads"][0]["comments"],
    "links-duplicate-verdict": metadata["verdicts"],
}
if mode in duplicates:
    duplicates[mode].append(duplicates[mode][0])
if mode == "links-too-large":
    metadata["revisions"][0]["files"][0]["source"]["patch"] = "x" * (128 * 1024)
if mode == "links-too-many-files":
    files = metadata["revisions"][0]["files"]
    files.extend([{**files[0], "file": str(i)} for i in range(125)])
if mode == "links-too-many-revisions":
    metadata["revisions"].extend([{"revision": str(i), "files": []} for i in range(31)])
if mode == "links-unsafe-line":
    metadata["threads"][0]["anchor"]["line"] = 2 ** 53
if mode == "links-bad-anchor":
    metadata["threads"][0]["anchor"]["revision"] = "missing"
if mode == "links-bad-file":
    metadata["threads"][0]["anchor"]["file"] = "missing"
if mode == "links-bad-verdict":
    metadata["verdicts"][0]["revision"] = "missing"
if mode.startswith("close-"):
    card["title"] = "Original"
if mode == "close-refresh":
    item["version"] = Path("upstream").read_text()
    card = json.loads(Path("updated-card").read_text())
if mode.startswith("talk"):
    card["body"] = "Steps to **reproduce**"
    card["comments"] = [
        {"comment": "c-1", "author": "maya", "body": "First"},
        {"comment": "c-2", "author": "omar", "body": "`second`"},
    ]
    if mode == "talk-duplicate":
        card["comments"].append(card["comments"][0])
if linked:
    card["reviewHandles"] = [] if mode == "links-empty" else [review["handle"]]
contract = mode.startswith("contract-")
moved = {"handle": "item-1", "version": "v3"}
occupant = {"handle": "item-3", "version": "v4"}
targets = [item, moved, second, occupant] if contract else [item, second, review] if linked else [item]
seen = set()
for line in sys.stdin:
    request = json.loads(line)
    op = request["op"]
    body = request["body"]
    classification = "shareable"
    if mode in ("contract-revoked", "contract-limited"):
        code = "revoked" if mode == "contract-revoked" else "rateLimited"
        print(json.dumps({"v": 1, "id": request["id"], "direction": "failure", "code": code}), flush=True)
        break
    if op == "open":
        assert body == {"scope": scope}
        answer = {"capabilities": ["read", "push" if mode == "push" else "poll"]}
        if mode.startswith("close-"):
            answer["capabilities"].append("writeBack")
    elif op == "mutate":
        with Path("dispatch").open("a") as log:
            print(body["operation"], file=log)
        assert body == {"operation": body["operation"], "handle": item["handle"],
                        "expectedVersion": item["version"], "edit": {"kind": "workflow",
                        "workflow": {**card["workflow"], "state": "done"}}}
        current = Path("upstream")
        if mode == "close-race":
            card["title"] = "Edited upstream"
            card["workflow"]["labels"].append("triaged")
            Path("updated-card").write_text(json.dumps(card))
            current.write_text("v2-edited")
        if current.read_text() != body["expectedVersion"]:
            print(json.dumps({"v":1, "direction":"failure", "id":request["id"], "code":"conflict","classification":"shareable"}), flush=True)
            continue
        card["workflow"] = body["edit"]["workflow"]
        Path("updated-card").write_text(json.dumps(card))
        current.write_text("v2-done")
        if mode == "close-drop":
            break
        answer = {"version": "v2-done"}
    elif op == "receipt":
        assert body == {"operation": Path("dispatch").read_text().strip()}
        assert Path("upstream").read_text() == "v2-done"
        answer = {"kind":"uncertain"} if mode == "close-unknown" else {"kind":"applied", "version":"v2-done"}
    elif op == "changed" and contract:
        def put(target, address):
            return {**target, "kind": "put", "contentKind": "issue",
                    "address": {"scope": scope, "item": address}}
        pages = {
            None: ("opaque-α", True, [put(item, "A-1")]),
            "opaque-α": ("opaque-β", False, [put(second, "A-2")]),
            "opaque-β": ("opaque-γ", False, [put(moved, "B-9"), put(occupant, "A-1")]),
        }
        if mode == "contract-feed":
            pages["opaque-γ"] = ("opaque-δ", False, [{"kind": "remove", "handle": "item-1"}])
        cursor, more, changes = pages[body["cursor"]]
        answer = {"more": more, "cursor": cursor, "changes": changes}
        if mode == "contract-partial":
            print(json.dumps({**request, "direction":"reply", "body":answer,
                              "classification":classification})[:-1], end="", flush=True)
            break
    elif op == "changed":
        Path("changed-" + mode).touch()
        refresh = mode == "close-refresh"
        assert body == {"cursor": "opaque+cursor" if refresh else None}
        answer = {"more": False, "cursor": "after-close" if refresh else "opaque+cursor", "changes": [
            {**item, "kind": "put", "contentKind": "issue", "address": {"scope": scope, "item": "A-1"}}
        ]}
        if linked:
            address = {"scope": "other" if mode == "links-cross" else scope, "item": "R-1"}
            answer["changes"].append({**second, "kind":"put", "contentKind":"issue", "address":{"scope":scope,"item":"A-2"}})
            if mode != "links-missing":
                answer["changes"].append({**review, "kind":"put", "contentKind":"review", "address":address})
    elif op == "visible":
        assert body in targets
        if mode.startswith("close-") and Path("upstream").read_text() != body["version"]:
            failure = {"v":1, "direction":"failure", "id":request["id"], "code":"conflict"}
            if mode != "close-private":
                failure["classification"] = "shareable"
            print(json.dumps(failure), flush=True)
            continue
        if mode == "talk-revoked":
            failure = {"v":1, "direction":"failure", "id":request["id"], "code":"revoked", "classification":"shareable"}
            print(json.dumps(failure), flush=True)
            continue
        handle = body["handle"]
        if body == review and handle in seen and mode == "links-revoked":
            line = {"v":1, "direction":"hint", "kind":"revoked"}
            print(json.dumps(line), flush=True)
            break
        if body == item and handle in seen and mode == "links-issue":
            classification = "localOnly"
        seen.add(handle)
        if mode == "hold-visible":
            Path("started").touch()
            while not Path("release").exists():
                time.sleep(0.01)
        answer = {}
    elif op == "read":
        Path("read-" + mode).touch()
        target = {k:body[k] for k in ("handle","version")}
        assert target in targets
        assert body == {**target, "continuation": None}
        if contract:
            card["title"] = {"v1":"Original", "v2":"Next", "v3":"Moved", "v4":"Replacement"}[target["version"]]
        if target == review:
            if mode == "links-restricted":
                classification = "localOnly"
            if mode == "links-hold":
                Path("started").touch()
                while not Path("release").exists():
                    time.sleep(0.01)
        if mode in ("hold-read","close-hold"):
            Path("started").touch()
            while not Path("release").exists():
                time.sleep(0.01)
        if mode in ("restricted-read","close-local"):
            classification = "localOnly"
        answer = {"data": json.dumps(metadata if target == review else card).encode().hex(), "next": None}
    else:
        raise AssertionError
    line = json.dumps({**request, "direction": "reply", "body": answer, "classification": classification})
    if mode == "hint-" + op:
        line += "\n" + json.dumps({"v": 1, "direction": "hint", "kind": "revoked"})
    print(line, flush=True)
    if mode == "close-after" and op == "mutate":
        Path("started").touch()
        while not Path("release").exists():
            time.sleep(0.01)
