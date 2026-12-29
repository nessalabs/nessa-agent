"""One agent program that does the same thing with every turn; launched only by the test suite."""
import json
import os
import sys

agent, version, conduct, model = sys.argv[1:5]
HARNESSES = {
    "claude": "@agentclientprotocol/claude-agent-acp",
    "codex": "@agentclientprotocol/codex-acp",
    "opencode": "OpenCode",
    "kiro": "Kiro CLI Agent",
    "antigravity": "Antigravity ACP Server",
    "quokka": "Quokka ACP",
}
session = agent + "-" + str(os.getpid())
# Claude is started on its model; the others are told it.
selected = {"model": model if agent == "claude" else "another", "mode": "unset"}
turn = None


def send(value):
    print(json.dumps({"jsonrpc": "2.0", **value}), flush=True)


def say(text):
    send({"method": "session/update", "params": {"sessionId": session, "update": {
        "sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}}})


def configuration():
    if agent == "kiro":
        return {"modes": {"currentModeId": selected["mode"], "availableModes": [{"id": model}]}}
    return {"configOptions": [
        {"id": "model", "currentValue": selected["model"], "options": [{"value": model}]},
        {"id": "mode", "currentValue": selected["mode"]},
    ]}


for line in sys.stdin:
    message = json.loads(line)
    method, params = message.get("method"), message.get("params", {})
    if method == "initialize":
        send({"id": message["id"], "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": HARNESSES[agent], "version": version},
            "agentCapabilities": {"loadSession": True, "sessionCapabilities": {"resume": {}}},
        }})
    elif method in ("session/new", "session/resume", "session/load"):
        session = params.get("sessionId", session)
        send({"id": message["id"], "result": {"sessionId": session, **configuration()}})
    elif method == "session/set_config_option":
        selected[params["configId"]] = params["value"]
        send({"id": message["id"], "result": configuration()})
    elif method == "session/set_mode":
        selected["mode"] = params["modeId"]
        send({"id": message["id"], "result": configuration()})
    elif method == "session/prompt":
        assert params["sessionId"] == session
        if conduct == "answers":
            say(next(block["text"] for block in params["prompt"] if block["type"] == "text"))
            send({"id": message["id"], "result": {"stopReason": "end_turn"}})
        elif conduct == "stalls":
            turn = message["id"]
            say("working")
        elif conduct == "asks":
            turn = message["id"]
            send({"id": 900, "method": "session/request_permission", "params": {
                "sessionId": session,
                "toolCall": {"toolCallId": "tool", "title": "Run the tests", "kind": "execute",
                             "status": "pending", "rawInput": {"command": "make test"},
                             "_meta": {"kiro": {"toolName": "shell"}}},
                "options": [{"optionId": "always", "name": "Always", "kind": "allow_always"},
                            {"optionId": "once", "name": "Once", "kind": "allow_once"},
                            {"optionId": "no", "name": "No", "kind": "reject_once"}]}})
        elif conduct == "malformed":
            print("not an answer", flush=True)
        elif conduct == "loses-answer":
            say("working")
            sys.exit(17)
        else:
            assert conduct == "dies", conduct
            sys.exit(17)
    elif method == "session/cancel" and turn is not None:
        send({"id": turn, "result": {"stopReason": "cancelled"}})
        turn = None
    elif method is None and message.get("id") == 900:
        say("told " + message["result"]["outcome"].get("optionId", "nothing"))
        send({"id": turn, "result": {"stopReason": "end_turn"}})
        turn = None
