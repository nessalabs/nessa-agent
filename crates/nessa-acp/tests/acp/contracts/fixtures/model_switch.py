"""Deterministic native-boundary model control fixture; no model/service calls."""
import json
import os
import sys

profile = sys.argv[1]
version = "0.76.0" if profile == "claude" else "1.12.0"
model = os.environ.get("ANTHROPIC_MODEL", "exact-fixture-model")
mode = "default" if profile == "claude" else "read-only"
session = "held-native-context"
active = None
prompts = 0
last_prompt = None
idle_failures = {"idle-model-error", "stale-error", "foreign-update"}.intersection(sys.argv)
adjust = "adjust" in sys.argv[2:]
steering = "steer" in sys.argv[2:]
steers = 0
handoff = "handoff" in sys.argv[2:]
# The agent keeps its permission mode across a model change, as Claude does.
keep = "keep" in sys.argv[2:]
mode_changes = []
prompt_models = []
model_changes = []
effort = "high" if adjust else None

def send(value):
    print(json.dumps(value), flush=True)

def result(id, value):
    send({"jsonrpc": "2.0", "id": id, "result": value})

def options():
    values = [{"id": "model", "currentValue": model, "options": [{"value": value} for value in (model, "gpt-6-astra", "gpt-5.6-terra", "selected-model")]}, {"id": "mode", "currentValue": mode}]
    if effort is not None:
        values.append({"id": "effort" if profile == "claude" else "reasoning_effort", "category": "thought_level", "currentValue": effort, "options": [{"value": x} for x in ("medium", "high")]})
    return {"configOptions": values}

def observed():
    if steering or handoff or keep:
        with open("model-steering-observed", "w") as record:
            json.dump({"steers": steers, "prompts": prompts, "promptModels": prompt_models, "modelChanges": model_changes, "modeChanges": mode_changes}, record)

def text(value):
    send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": value}}}})

for line in sys.stdin:
    message = json.loads(line)
    method = message.get("method")
    params = message.get("params", {})
    id = message.get("id")
    if method == "initialize":
        result(id, {"_meta": {"steering": {"supported": steering}}, "protocolVersion": 1, "agentInfo": {"name": "claude-code-acp" if profile == "claude" else "@agentclientprotocol/codex-acp", "version": version}, "agentCapabilities": {"promptCapabilities": {"image": handoff}, "sessionCapabilities": {"resume": {}}}})
    elif method in ("session/new", "session/resume"):
        session = params.get("sessionId", session)
        observed()
        result(id, {"sessionId": session, **options()})
    elif method == "session/set_config_option":
        assert params["sessionId"] == session
        if params["configId"] == "model":
            if last_prompt is not None and "foreign-update" in idle_failures:
                send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "another-session", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "unrelated"}}}})
                continue
            if last_prompt is not None and idle_failures:
                failed = last_prompt if "stale-error" in sys.argv else id
                send({"jsonrpc": "2.0", "id": failed, "error": {"code": -32099, "message": "request refused"}})
                continue
            if active is not None and "finish-first" in sys.argv:
                result(active, {"stopReason": "end_turn"})
                active = None
                continue
            if active is not None and ("model-error" in sys.argv or "prompt-error" in sys.argv):
                failed = active if "prompt-error" in sys.argv else id
                send({"jsonrpc": "2.0", "id": failed, "error": {"code": -32099, "message": "request refused"}})
                continue
            if "hold-step" in sys.argv and params["value"] == "claude-haiku-4-5-20251001":
                os.mkfifo("model-reply")
                with open("model-reply", "rb") as gate:
                    assert gate.read(1) == b"1"
            model = params["value"]
            model_changes.append(model)
            observed()
            if adjust and model in ("claude-haiku-4-5-20251001", "gpt-5.6-terra"):
                if not keep:
                    mode = "default" if profile == "claude" else "read-only"
                effort = None if profile == "claude" else "medium"
        elif params["configId"] == "mode":
            mode = params["value"]
            if "hold-step" in sys.argv and mode == "default" and model == "claude-haiku-4-5-20251001":
                open("step-down-sent", "w").close()
                continue
            mode_changes.append(mode)
            observed()
        elif params["configId"] in ("effort", "reasoning_effort"):
            effort = params["value"]
        else:
            raise AssertionError(params)
        result(id, options())
        if active is not None and not steering:
            # The existing native prompt settles after the configuration receipt.
            text("old turn preserved")
            result(active, {"stopReason": "end_turn"})
            active = None
    elif method == "session/prompt":
        last_prompt = id
        prompts += 1
        prompt_models.append(model)
        observed()
        text("native turn running")
        if prompts == 1 and not keep and not idle_failures:
            active = id
        else:
            result(id, {"stopReason": "end_turn"})
    elif method == "_session/steering":
        assert steering and active is not None
        steers += 1
        observed()
        result(id, {"outcome": "injected"})
        text("native steer accepted")
        result(active, {"stopReason": "end_turn"})
        active = None
    elif method == "session/close":
        result(id, {})
    elif method == "shutdown":
        result(id, {})
    elif method == "exit":
        break
    else:
        raise AssertionError(message)

observed()
