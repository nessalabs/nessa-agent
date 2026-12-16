#!/usr/bin/python3
import json
import os
from pathlib import Path
import sys
import time

request = json.loads(sys.stdin.buffer.readline())
assert not sys.stdin.buffer.read()
assert request == {
    "v": 1, "direction": "request", "op": "open", "id": request["id"],
    "body": {"scope": "synthetic-team-42"},
}
assert "HOME" not in os.environ
Path("started").touch()
mode = Path("scenario").read_text()
print("synthetic-private-diagnostic", file=sys.stderr)
reply = {
    "v": 1, "direction": "reply", "op": "open", "id": request["id"],
    "classification": "shareable", "body": {"capabilities": ["read", "poll"]},
}
if mode == "held":
    while not Path("release").exists():
        time.sleep(0.01)
elif mode == "local":
    reply["classification"] = "localOnly"
elif mode == "missing":
    del reply["classification"]
elif mode == "sequence":
    reply = [1, request["id"], "reply", "open", "shareable", [["read"]]]
elif mode == "map-capability":
    reply["body"]["capabilities"] = [{"read": None}]
elif mode == "duplicate-key":
    print(json.dumps(reply).replace('"shareable"', '"localOnly", "classification": "shareable"'))
    sys.exit()
elif mode == "duplicate":
    reply["body"]["capabilities"] = ["read", "read"]
elif mode == "no-read":
    reply["body"]["capabilities"] = ["writeBack"]
elif mode == "stale":
    reply["id"] = "wrong"
elif mode == "oversize":
    print("x" * (1024 * 1024 + 1))
    sys.exit()
elif mode == "secret":
    reply["credential"] = "synthetic-private-diagnostic"
elif mode == "timeout":
    time.sleep(60)
elif mode == "crash":
    sys.exit(1)
print(json.dumps(reply))
if mode == "revoke":
    print(json.dumps({"v": 1, "direction": "hint", "kind": "revoked"}))
