"""ACP test handler for Codex adapter tests; launched only by the test suite."""
import json
import os
import pathlib
import subprocess
import sys

mode = sys.argv[1]
approval_mode = {"approval-auto": "agent", "approval-full": "agent-full-access"}.get(mode, "read-only")
root = pathlib.Path.cwd()
session = "codex-thread-" + str(os.getpid())

# Codex takes its model and its instructions from its own configuration, not
# from the ACP session request. The launch environment is the whole of what this
# binding gets to say before the protocol starts, so it is checked here.
config = json.loads(os.environ["CODEX_CONFIG"])
model = config["model"]
if mode == "provider-model-id":
    assert model == "global.openai.exact-fixture-model", model
assert os.environ["INITIAL_AGENT_MODE"] == approval_mode
assert os.environ["NO_BROWSER"] == "1"
if mode == "instructions":
    assert config["instructions"] == "Core instructions.\nPlugin instructions."
else:
    assert "instructions" not in config
# Session override the pinned adapter forwards into thread/start. By default
# user hooks and the legacy notify command are requested off. Seeing the
# request here is not the effective configuration: managed layers can restore
# either setting, and the binding reports native hook suppression as
# unsupported for that. `native-hooks` is the opt-in: both keys are absent,
# and the planted command hook runs.
if mode == "hooks-record":
    # Either shape is accepted. The test reads what this process start sent.
    launches_path = root / "launches"
    launches = json.loads(launches_path.read_text()) if launches_path.exists() else []
    launches.append(os.getpid())
    launches_path.write_text(json.dumps(launches))
    (root / ("hooks-launch-" + str(os.getpid()))).write_text(json.dumps({
        "features": config.get("features"),
        "notify": config["notify"] if "notify" in config else None,
    }))
elif mode == "native-hooks":
    assert "features" not in config
    assert "notify" not in config
    spec_path = root / "native-hook.json"
    assert spec_path.is_file(), "native-hooks mode requires a planted hook"
    spec = json.loads(spec_path.read_text())
    subprocess.run(
        [sys.executable, spec["script"], *spec["argv"]],
        input=json.dumps(spec["payload"]).encode(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
else:
    assert config["features"] == {"hooks": False}
    assert config["notify"] == []

(root / "pid").write_text(str(os.getpid()))
selected = "codex-default"
selected_mode = approval_mode
configured_steps = []
pending = None


def send(value):
    print(json.dumps({"jsonrpc": "2.0", **value}), flush=True)


def result(id, value):
    send({"id": id, "result": value})


def update(value):
    send({"method": "session/update", "params": {"sessionId": session, "update": value}})


def text(value):
    update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": value}})


# codex-acp 1.12 lists `reasoning_effort` (category `thought_level`) only once
# a model is selected; on gpt-6-astra and gpt-5.6-sol it offers `ultra` past
# `max` and no `none`.
EFFORT_CHOICES = ["low", "medium", "high", "xhigh", "max", "ultra"]
effort = "medium"


def configs():
    offered = ["codex-default"] if mode == "model-not-offered" else ["codex-default", model]
    current = "agent-full-access" if mode == "mode-refused" else selected_mode
    options = [
        {"id": "model", "currentValue": selected,
         "options": [{"value": value} for value in offered]},
        {"id": "mode", "currentValue": current},
    ]
    if selected == model:
        options.append({"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level",
                        "type": "select", "currentValue": effort,
                        "options": [{"value": value, "name": value} for value in EFFORT_CHOICES]})
    return {"configOptions": options}


def command_tool_call():
    return {
        "sessionUpdate": "tool_call",
        "toolCallId": "command-1",
        "name": "exec_command",
        "kind": "execute",
        "title": "npm test",
        "status": "pending",
        "rawInput": {"command": "npm test", "cwd": str(root)},
        "content": [{"type": "terminal", "terminalId": "command-1"}],
        "_meta": {"terminal_info": {"cwd": str(root), "terminal_id": "command-1"}},
    }


for line in sys.stdin:
    msg = json.loads(line)
    method = msg.get("method")
    if method == "initialize":
        if mode.startswith("failure-"):
            air = msg["params"]["clientCapabilities"]["_meta"]["jetbrains"]["air"]
            assert air["version"] == 1 and "sessionFailure" in air["capabilities"], air
        name = "@example/codex-acp" if mode == "wrong-harness" else "@agentclientprotocol/codex-acp"
        version = "9.9.9" if mode == "wrong-version" else "1.12.0"
        result(msg["id"], {
            "protocolVersion": 1,
            "agentInfo": {"name": name, "title": "Codex", "version": version},
            "agentCapabilities": {"sessionCapabilities": {"resume": {}},
                                  "promptCapabilities": {"image": mode == "image-input"}},
            "_meta": {"steering": {"supported": True}},
        })
    elif method in ("session/new", "session/resume"):
        # Where the only live run against a real Codex ended. Its adapter
        # refuses here, before any session exists, when nothing has signed it
        # in — the client sent no `authenticate` and the launch named no
        # default sign-in request. Covered so the binding's answer on that path
        # is a contract rather than something only a live run ever sees.
        if mode == "not-signed-in":
            send({"id": msg["id"], "error": {"code": -32000, "message": "Authentication required"}})
            continue
        params = msg["params"]
        # Codex is told the workspace and the trusted MCP servers, and nothing
        # else: a model or a tool policy arriving here would be this binding
        # configuring a session Codex does not configure that way.
        assert set(params) <= {"cwd", "mcpServers", "sessionId"}
        # Compared as resolved paths. `Path.cwd()` is the physical directory,
        # and on macOS a temporary directory reaches this process as a symlink
        # into /private, so comparing the strings would fail everywhere the
        # workspace is correct but spelled the other way.
        assert pathlib.Path(params["cwd"]).resolve() == root
        # In `stand-ins` mode, the MCP server entries each session request
        # carried, by method, for the test to read back; otherwise none.
        if mode == "stand-ins":
            (root / ("mcp-servers-" + method.split("/")[1])).write_text(json.dumps(params["mcpServers"]))
            # And the open's credential the process was started with.
            (root / ("open-credential-" + method.split("/")[1])).write_text(
                os.environ.get("NESSA_FIXTURE_OPEN_CREDENTIAL", "")
            )
        else:
            assert params["mcpServers"] == []
        if method == "session/resume":
            session = params["sessionId"]
            # Named so a test can tell a resumed session from a second new one:
            # both answer a prompt, and only one of them is the restart path.
            (root / "resumed").write_text(session)
            # No `sessionId` back. The real adapter's `resumeSession` returns
            # models, modes and config options and nothing else — only
            # `forkSession` names a session — so answering with one would
            # exercise the identity check in the branch Codex never takes.
            result(msg["id"], configs())
            continue
        result(msg["id"], {"sessionId": session, **configs()})
    elif method == "session/set_config_option":
        params = msg["params"]
        assert params["sessionId"] == session
        configured_steps.append(params["configId"])
        if params["configId"] == "reasoning_effort":
            # Only listed once the model is selected, so only then accepted.
            if selected != model or params["value"] not in EFFORT_CHOICES:
                send({"id": msg["id"], "error": {"code": -32602, "message": "Invalid params"}})
                continue
            if mode != "effort-misreported":
                effort = params["value"]
            result(msg["id"], configs())
            continue
        if params["configId"] == "model":
            if mode == "live-model-provider-id" and selected == model:
                assert params["value"] == "global.openai.second-fixture-model", params["value"]
                model = params["value"]
            else:
                assert params["value"] == model
            # Codex reporting its own configuration while this binding is still
            # applying it: the model it names is the one it had, because the
            # selection being answered here has not been made yet.
            if mode == "startup-update-configuring":
                update({"sessionUpdate": "config_option_update", **configs()})
            if mode == "model-refused":
                send({"id": msg["id"], "error": {"code": -32042, "message": "unknown model"}})
                continue
            selected = model
        else:
            # The model is always settled first: a refused model must not leave
            # a session that has been put into its approval mode anyway.
            if mode == "live-approval":
                assert configured_steps[:2] == ["model", "mode"], configured_steps
                assert params["value"] in ("read-only", "agent", "agent-full-access")
                selected_mode = params["value"]
            else:
                # An effort level, where one is selected, follows the model.
                assert configured_steps in (
                    ["model", "mode"], ["model", "reasoning_effort", "mode"]
                ), configured_steps
                assert params["value"] == approval_mode
            # One line per process that got this far. A resumed session is a
            # fresh process, so the count is how many times this binding
            # configured a session — which is the only way a test can see that
            # a restored session was configured again rather than used as
            # Codex left it.
            with (root / "configured").open("a") as log:
                log.write(json.dumps(configured_steps) + "\n")
        result(msg["id"], configs())
    elif method == "session/prompt":
        pending = msg["id"]
        if mode == "steering-stall":
            # The turn runs until it is stopped.
            text("running")
            continue
        if mode == "terminal-command":
            update(command_tool_call())
            # Terminal output arrives as deltas, one frame per chunk, and the
            # completion then repeats the whole of it. More than one chunk,
            # because one chunk cannot show a later frame overwriting an
            # earlier one.
            for chunk in ("compiling\n", "2 passed\n"):
                update({"sessionUpdate": "tool_call_update", "toolCallId": "command-1",
                        "_meta": {"terminal_output_delta": {"data": chunk, "terminal_id": "command-1"}}})
            update({"sessionUpdate": "tool_call_update", "toolCallId": "command-1", "status": "completed",
                    "rawOutput": {"formatted_output": "compiling\n2 passed\n", "exit_code": 0},
                    "_meta": {"terminal_exit": {"exit_code": 0, "signal": None, "terminal_id": "command-1"}}})
        elif mode in ("deadline-decline", "deadline-cancel-only", "deadline-decline-unasked-cancel",
                      "deadline-allow-named-cancel", "declined-cancel-only",
                      "chosen-cancel-unanswered"):
            # A later prompt in the same session, after cancel already ended
            # the turn. The session is still open.
            if mode in ("deadline-cancel-only", "declined-cancel-only") and (root / "permission-outcome").exists():
                text("turn-2-open")
                result(pending, {"stopReason": "end_turn"})
                pending = None
                continue
            # Real Codex ACP 1.12.0 shapes. Command decisions offer decline
            # then cancel, both reject_once. File edits offer only cancel.
            if mode in ("deadline-decline", "deadline-decline-unasked-cancel"):
                options = [
                    {"optionId": "allow_once", "kind": "allow_once", "name": "Yes"},
                    {"optionId": "cancel", "kind": "reject_once", "name": "No, and tell Codex what to do differently"},
                    {"optionId": "decline", "kind": "reject_once", "name": "No, continue without running it"},
                ]
                call = {"toolCallId": "command-1", "kind": "execute", "status": "pending", "title": "Run tests",
                        "rawInput": {"command": "cargo test"}}
            elif mode == "deadline-allow-named-cancel":
                # Malformed: Codex's stopping id on an allow. Picking it is an
                # allow, so it does not stop the turn.
                options = [
                    {"optionId": "cancel", "kind": "allow_once", "name": "Yes"},
                    {"optionId": "decline", "kind": "reject_once", "name": "No"},
                ]
                call = {"toolCallId": "command-1", "kind": "execute", "status": "pending", "title": "Run tests",
                        "rawInput": {"command": "cargo test"}}
            else:
                options = [
                    {"optionId": "allow_once", "kind": "allow_once", "name": "Yes, proceed"},
                    {"optionId": "allow_always", "kind": "allow_always", "name": "Yes, and don't ask again for this session"},
                    {"optionId": "cancel", "kind": "reject_once", "name": "No, and tell Codex what to do differently"},
                ]
                call = {"toolCallId": "file-change-1", "kind": "edit", "status": "pending", "title": "Edit config",
                        "locations": [{"path": str(root / "config.txt")}]}
            update({"sessionUpdate": "tool_call", **call})
            asked = {key: value for key, value in call.items() if key != "title"}
            if mode == "declined-cancel-only":
                asked["locations"] = []
            send({"id": "file-review", "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": asked,
                "options": options,
            }})
            continue
        elif mode in ("file-change-permission", "mcp-sparse-permission"):
            if mode == "mcp-sparse-permission":
                update({"sessionUpdate": "tool_call", "toolCallId": "file-change-1", "kind": "execute",
                        "title": "mcp.probe.record_probe", "status": "in_progress",
                        "rawInput": {"server": "probe", "tool": "record_probe", "arguments": {"marker": "fixture"}},
                        "_meta": {"is_mcp_tool_call": True}})
                call = {"toolCallId": "file-change-1", "kind": "execute", "status": "pending"}
                meta = {"is_mcp_tool_approval": True}
            else:
                call = {"toolCallId": "file-change-1", "kind": "edit", "status": "pending", "locations": [{"path": "/workspace/config.txt"}]}
                meta = {"permission": {"version": 1, "title": "Make edits?"}}
            send({"id": "file-review", "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": call,
                "options": [
                    {"optionId": "allow_once", "kind": "allow_once", "name": "Allow Once"},
                    {"optionId": "allow_always", "kind": "allow_always", "name": "Allow for Session"},
                    {"optionId": "reject_once", "kind": "reject_once", "name": "Reject"},
                ], "_meta": meta,
            }})
            continue
        elif mode.startswith("failure-"):
            update({"sessionUpdate": "session_info_update", "_meta": {"jetbrains": {"air": {
                "version": 1, "sessionFailure": {"id": "turn-1:notice", "revision": 1, "category": "unknown",
                                                 "severity": "warning", "title": "Reconnecting...", "actions": []}}}}})
            if mode == "failure-warning":
                text("answered")
                result(pending, {"stopReason": "end_turn", "_meta": {"jetbrains": {"air": {
                    "version": 1, "sessionFailure": {"id": "turn-1:notice", "revision": 1, "category": "unknown",
                                                     "severity": "warning", "title": "Reconnecting...", "actions": []}}}}})
                pending = None
                continue
            category, actions, title = {
                "failure-bad-request": ("request", [], '{"type":"error","error":{"type":"invalid_request_error","message":"The provided model identifier is invalid."}}'),
                "failure-usage-limit": ("limit", [], "You've hit your usage limit."),
                "failure-rate-limit": ("limit", ["retry"], "Rate limit reached."),
                "failure-sign-in": ("access", ["login"], "Unauthorized"),
            }[mode]
            result(pending, {"stopReason": "end_turn", "usage": {"inputTokens": 120, "outputTokens": 7, "totalTokens": 127}, "_meta": {
                "quota": {"token_count": None, "model_usage": []},
                "jetbrains": {"air": {"version": 1, "sessionFailure": {
                    "id": "turn-1:error", "revision": 1, "category": category, "severity": "error",
                    "title": title, "actions": actions}}}}})
            pending = None
            continue
        elif mode in ("image-input", "image-plain"):
            (root / "prompt-observed").write_text(json.dumps(msg["params"]["prompt"]))
            text("image received")
        else:
            text(msg["params"]["prompt"][0]["text"])
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif method == "_session/steering":
        # steering-stall: the steer is never answered.
        (root / "steering-observed").write_text("yes")
    elif method == "session/cancel":
        (root / "cancel-observed").write_text("yes")
        if pending is not None:
            result(pending, {"stopReason": "cancelled"})
            pending = None
    elif msg.get("id") == "file-review":
        if mode in ("deadline-decline", "deadline-cancel-only", "deadline-decline-unasked-cancel",
                    "deadline-allow-named-cancel", "declined-cancel-only",
                    "chosen-cancel-unanswered"):
            (root / "permission-outcome").write_text(json.dumps(msg["result"]))
        else:
            outcome = msg["result"]["outcome"]
            (root / "permission-outcome").write_text(json.dumps(outcome))
        if mode == "chosen-cancel-unanswered":
            continue
        if mode in ("deadline-cancel-only", "declined-cancel-only"):
            # Real Codex stops the turn when cancel is selected. The edit
            # does not complete and the prompt does not continue.
            result(pending, {"stopReason": "cancelled"})
            pending = None
            continue
        if mode in ("deadline-decline-unasked-cancel", "deadline-allow-named-cancel"):
            # Neither decline nor an allow stops the turn. The prompt then
            # ends on its own: no session/cancel was sent.
            assert msg["result"]["outcome"]["optionId"] in ("decline", "cancel")
            result(pending, {"stopReason": "cancelled"})
            pending = None
            continue
        update({"sessionUpdate": "tool_call_update", "toolCallId": "file-change-1", "status": "completed"})
        result(pending, {"stopReason": "end_turn"})
        pending = None
