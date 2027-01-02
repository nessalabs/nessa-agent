"""ACP test handler for Claude adapter tests; launched only by the test suite."""
import json
import os
import pathlib
import select
import signal
import subprocess
import sys
import time

mode = sys.argv[1]
root = pathlib.Path.cwd()

def run_planted_hook(root):
    """Run the planted command hook when this launch omitted suppression.

    stdout is the ACP stream, so the hook's own output is captured. `record`
    mode writes only its log.
    """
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

model = os.environ["ANTHROPIC_MODEL"]
approval_mode = {"approval-auto": "auto", "approval-auto-fallback": "auto", "approval-full": "bypassPermissions"}.get(mode, "default")
assert model == os.environ["ANTHROPIC_CUSTOM_MODEL_OPTION"]
assert os.environ["CLAUDE_CODE_MAX_OUTPUT_TOKENS"] == "100"
session = str(os.getpid())
def prompt_text(blocks):
    # A message of images alone has no text block.
    return next((block["text"] for block in blocks if block["type"] == "text"), "")
def record(name, value):
    temporary = root / (name + ".tmp")
    temporary.write_text(value)
    temporary.replace(root / name)
class StdinLines:
    """Lines from stdin, read without the text wrapper pulling the next one ahead.

    The stopped-reply wait has to notice a session/prompt that arrives while
    it is waiting, and still hand every other line to the main loop.
    """
    def __init__(self, fd):
        self.fd = fd
        self.pending = []
        self.partial = b""
        self.eof = False
        os.set_blocking(fd, False)

    def _consume(self):
        while True:
            try:
                chunk = os.read(self.fd, 65536)
            except BlockingIOError:
                return
            if chunk == b"":
                self.eof = True
                if self.partial:
                    self.pending.append(self.partial.decode())
                    self.partial = b""
                return
            self.partial += chunk
            while b"\n" in self.partial:
                line, self.partial = self.partial.split(b"\n", 1)
                self.pending.append(line.decode())

    def next_line(self):
        while not self.pending and not self.eof:
            try:
                select.select([self.fd], [], [])
            except InterruptedError:
                continue
            self._consume()
        if self.pending:
            return self.pending.pop(0)
        return ""

    def wait_for_file(self, name, seconds=5):
        deadline = time.time() + seconds
        seen = 0
        while time.time() < deadline:
            if (root / name).exists():
                return
            remaining = deadline - time.time()
            if remaining <= 0:
                break
            try:
                select.select([self.fd], [], [], min(0.01, remaining))
            except InterruptedError:
                continue
            self._consume()
            for line in self.pending[seen:]:
                try:
                    incoming = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if incoming.get("method") == "session/prompt":
                    record("prompt-before-release", line)
            seen = len(self.pending)
        record("release-wait-expired", "yes")
        sys.exit(1)

if mode == "identity-credentials":
    assert os.environ["NESSA_FIXTURE_CREDENTIAL"] in ("synthetic-secret-one", "synthetic-secret-two")
    assert os.environ["CLAUDE_CONFIG_DIR"] == "/fixture/config-a"
    record("credential-received", "yes")

record("pid", session)
launches_path = root / "launches"
launches = json.loads(launches_path.read_text()) if launches_path.exists() else []
launches.append(os.getpid())
record("launches", json.dumps(launches))
history = []
pending = None
child = None
permission_id = "provider-permission"
provider_cancel_mode = mode in ("permission-provider-cancel", "permission-provider-cancel-string")
cancelled_permission_id = "cancelled-review" if mode.endswith("-string") else 42

def send(value):
    print(json.dumps({"jsonrpc": "2.0", **value}), flush=True)

def result(id, value):
    send({"id": id, "result": value})

# claude-agent-acp 0.76.0 lists its effort option, category `thought_level`,
# with its own `default` first; on Haiku 4.5 it lists none (`effort-none`).
EFFORT_CHOICES = ["default", "low", "medium", "high", "xhigh", "max"]
effort = "default"
mode_selected = False


def configs(selected=model, permission_mode=None):
    if permission_mode is None:
        permission_mode = approval_mode if mode_selected else "default"
    options = [{"id": "model", "currentValue": selected}, {"id": "mode", "currentValue": permission_mode}]
    if mode != "effort-none":
        options.append({"id": "effort", "name": "Effort", "category": "thought_level", "type": "select",
                        "currentValue": effort,
                        "options": [{"value": value, "name": value} for value in EFFORT_CHOICES]})
    return {"configOptions": options}

def duplicate_configs(id):
    response = configs()
    response["configOptions"].append({"id": id, "currentValue": "bypassPermissions" if id == "mode" else "alias"})
    return response


def update(value, sid=None):
    send({"method": "session/update", "params": {"sessionId": session if sid is None else sid, "update": value}})

def text(value="hello", sid=None):
    update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": value}}, sid)

def tool(name="Write"):
    given = {"file_path": str(root / "fixture.txt")}
    if name != "Read":
        given["content"] = "fixture"
    return {"toolCallId": "file-1", "title": "Write fixture.txt", "kind": "edit", "status": "pending",
            "_meta": {"claudeCode": {"toolName": name}}, "rawInput": given}

if mode == "startup-stall":
    time.sleep(20)
    sys.exit(0)
if mode in ("slow-launch", "slow-launch-session-stall"):
    # Stands in for the operating system scanning a freshly written runtime on
    # its first execution: nothing is read or written until the test, having
    # moved its clock through the launch, creates `launched`, so the delay
    # lands entirely before the child answers anything.
    while not (root / "launched").exists():
        time.sleep(0.01)
if mode == "ignore-stop":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    def reap(_signal, _frame):
        try:
            while os.waitpid(-1, os.WNOHANG)[0]:
                pass
        except ChildProcessError:
            pass
    signal.signal(signal.SIGCHLD, reap)

stdin_lines = StdinLines(sys.stdin.fileno())

def wait_for_release(name):
    stdin_lines.wait_for_file(name)

while True:
    line = stdin_lines.next_line()
    if line == "":
        break
    msg = json.loads(line)
    method = msg.get("method")
    if method == "initialize":
        if mode == "startup-update-before-initialize":
            update({"sessionUpdate": "current_mode_update", "currentModeId": "default"})
        assert msg["params"]["clientCapabilities"]["terminal"] is False
        if mode == "questions-disabled":
            assert "elicitation" not in msg["params"]["clientCapabilities"]
        result(msg["id"], {"protocolVersion": 1, "agentInfo": {"version": "wrong" if mode == "wrong-version" else "0.76.0"}, "agentCapabilities": {"promptCapabilities": {"image": "image" in mode}, "sessionCapabilities": {} if (mode == "resume-unsupported" or (mode == "steering-resume-removed" and (root / "saved-session").exists())) else {"resume": {}}}, "_meta": {"steering": {"supported": mode.startswith("steering") and mode != "steering-unsupported" and not (mode == "steering-capabilities-change" and (root / "saved-session").exists())}}})
    elif method in ("session/new", "session/resume"):
        if mode == "startup-update-before-session":
            update({"sessionUpdate": "current_mode_update", "currentModeId": "default"})
        saved = root / "saved-session"
        if method == "session/resume":
            if mode == "uninvoked-context" and not saved.exists():
                send({"id": msg["id"], "error": {"code": -32002, "message": "Resource not found"}})
                continue
            assert saved.exists(), "cannot restore missing session"
            state = json.loads(saved.read_text())
            if mode == "uninvoked-context" and msg["params"]["sessionId"] != state["id"]:
                send({"id": msg["id"], "error": {"code": -32002, "message": "Resource not found"}})
                continue
            assert msg["params"]["sessionId"] == state["id"]
            session = state["id"]
            history = state["history"]
            record("resume-observed", session)
            if mode == "resume-gated":
                while not (root / "resume-healthy").exists():
                    time.sleep(0.005)
            if mode == "resume-stall":
                time.sleep(20)
                continue
            if mode == "resume-failure" or (mode == "resume-retry" and not (root / "resume-healthy").exists()):
                send({"id": msg["id"], "error": {"code": -32001, "message": "restore failed"}})
                continue
            if mode == "resume-wrong-id":
                result(msg["id"], {"sessionId": "different-session", **configs()})
                continue
        else:
            if (root / "new-session-refused").exists():
                send({"id": msg["id"], "error": {"code": -32003, "message": "new session refused"}})
                continue
            if mode == "uninvoked-context" and (root / "hold-new-context").exists():
                record("new-context-waiting", session)
                stdin_lines.wait_for_file("release-new-context")
            if mode in ("new-session-stall", "slow-launch-session-stall"):
                record("new-session-wait", session)
                time.sleep(20)
                continue
            count_path = root / "new-session-count"
            count = int(count_path.read_text()) if count_path.exists() else 0
            record("new-session-count", str(count + 1))
            if mode != "uninvoked-context":
                record("saved-session", json.dumps({"id": session, "history": history}))
        if mode == "system-prompt":
            assert msg["params"]["_meta"]["systemPrompt"] == "Core instructions.\nPlugin instructions."
            assert set(msg["params"]["_meta"]) == {"systemPrompt", "claudeCode"}
        else:
            assert "systemPrompt" not in msg["params"]["_meta"]
        options = msg["params"]["_meta"]["claudeCode"]["options"]
        assert options["model"] == model
        assert options["permissionMode"] == approval_mode
        assert options["settings"]["permissions"]["defaultMode"] == approval_mode
        assert options["tools"] == ([] if mode == "questions-disabled" else {"type": "preset", "preset": "claude_code"})
        assert "Bash" in options["disallowedTools"]
        assert "Bash" in options["settings"]["permissions"]["deny"]
        for canonical in ("TaskOutput", "TaskStop"):
            assert canonical in options["disallowedTools"]
            assert canonical in options["settings"]["permissions"]["deny"]
        for historical in ("BashOutput", "KillShell"):
            assert historical not in options["disallowedTools"]
            assert historical not in options["settings"]["permissions"]["deny"]
        # Native approval presets own their asks; explicit Nessa denials stay fixed.
        assert "ask" not in options["settings"]["permissions"]
        if mode == "native-hooks":
            assert "disableAllHooks" not in options["settings"]
            assert options["settingSources"] == ["user", "project", "local"]
            run_planted_hook(root)
        elif mode == "hooks-record":
            # Either shape is accepted. The test reads what this process start sent.
            record(
                "hooks-launch-" + str(os.getpid()),
                json.dumps({
                    "settingSources": options.get("settingSources"),
                    "disableAllHooks": options["settings"].get("disableAllHooks"),
                }),
            )
        else:
            assert options["settingSources"] == []
            assert options["settings"]["disableAllHooks"] is True
        servers = msg["params"]["mcpServers"]
        # In `stand-ins` mode, the MCP server entries each session request
        # carried, by method, for the test to read back; otherwise none.
        if mode == "stand-ins":
            record("mcp-servers-" + method.split("/")[1], json.dumps(servers))
            # And the open's credential the process was started with.
            record(
                "open-credential-" + method.split("/")[1],
                os.environ.get("NESSA_FIXTURE_OPEN_CREDENTIAL", ""),
            )
        elif mode not in ("forwarded-result", "own-history-read"):
            assert servers == []
        record("api-key-helper", json.dumps(options["settings"].get("apiKeyHelper")))
        assert options["settings"]["allowedMcpServers"] == [{"serverName": server["name"]} for server in servers]
        response = configs("alias" if mode == "wrong-model" else model, approval_mode)
        if mode.startswith("duplicate-session-"):
            response = duplicate_configs(mode.removeprefix("duplicate-session-"))
        if method == "session/new" or mode != "resume-no-id":
            response["sessionId"] = "s" * 257 if mode == "oversized-session-id" else session
        result(msg["id"], response)
    elif method == "session/set_config_option" and msg["params"]["configId"] == "effort":
        requested = msg["params"]["value"]
        with (root / "effort-steps").open("a") as log:
            log.write(json.dumps(["effort", requested, mode_selected]) + "\n")
        if requested not in EFFORT_CHOICES or mode == "effort-none":
            send({"id": msg["id"], "error": {"code": -32603, "message": "Internal error",
                  "data": {"details": "Invalid value for config option effort: " + requested}}})
            continue
        if mode != "effort-misreported":
            effort = requested
        result(msg["id"], configs())
    elif method == "session/set_config_option":
        if mode == "stop-then-setting" and pending is not None:
            record("setting-asked", "asked")
            continue
        if mode.startswith("live-approval"):
            requested = msg["params"]["value"]
            assert requested in ("default", "auto", "bypassPermissions")
            if requested != "default":
                # Claude may publish its mode before answering the RPC.
                update({"sessionUpdate": "current_mode_update", "currentModeId": requested})
            effective = (
                "acceptEdits"
                if mode == "live-approval-fallback" and requested == "auto"
                else requested
            )
            result(msg["id"], configs(permission_mode=effective))
            if mode == "live-approval-stale-update" and requested == "auto":
                update({"sessionUpdate": "current_mode_update", "currentModeId": "default"})
            continue
        if mode in ("startup-permission-missing-id", "startup-permission-null-id"):
            request = {"method": "session/request_permission", "params": {"sessionId": session}}
            if mode == "startup-permission-null-id":
                request["id"] = None
            send(request)
        elif mode == "startup-update-mode":
            update({"sessionUpdate": "current_mode_update", "currentModeId": "bypassPermissions"})
        elif mode == "startup-update-model":
            update({"sessionUpdate": "config_option_update", **configs("alias")})
        elif mode.startswith("startup-update-duplicate-"):
            update({"sessionUpdate": "config_option_update", **duplicate_configs(mode.removeprefix("startup-update-duplicate-"))})
        elif mode == "startup-update-wrong-session":
            update({"sessionUpdate": "current_mode_update", "currentModeId": "default"}, "other-session")
        elif mode == "startup-update-output":
            text("unsolicited startup output")
        elif mode == "startup-update-mode-option":
            # The mode this binding is in the act of setting, reported while the
            # request that sets it is still in flight.
            update({"sessionUpdate": "config_option_update", **configs(permission_mode="bypassPermissions")})
        elif mode == "startup-update-valid":
            update({"sessionUpdate": "config_option_update", **configs()})
            update({"sessionUpdate": "current_mode_update", "currentModeId": "default"})
            update({"sessionUpdate": "available_commands_update", "availableCommands": []})
        assert msg["params"]["value"] == approval_mode
        with (root / "effort-steps").open("a") as log:
            log.write(json.dumps(["mode", msg["params"]["value"], mode_selected]) + "\n")
        mode_selected = True
        if mode == "configuration-stall" or (mode == "configuration-stall-on-resume" and len(launches) > 1):
            record("configuration-wait", session)
            time.sleep(20)
            continue
        if mode == "configuration-error":
            send({"id": msg["id"], "error": {"code": -32042, "message": "configuration failed"}})
            continue
        response = configs(permission_mode=(
            "bypassPermissions" if mode == "wrong-mode"
            else "acceptEdits" if mode == "approval-auto-fallback"
            else approval_mode
        ))
        if mode.startswith("duplicate-config-"):
            response = duplicate_configs(mode.removeprefix("duplicate-config-"))
        result(msg["id"], response)
        if mode == "blocked-prompt-write":
            signal.pause()
        if mode == "idle-config-change" or (mode == "idle-config-change-once" and len(launches) == 1):
            update({"sessionUpdate": "config_option_update", **configs("alias")})
    elif method == "session/prompt":
        assert pending is None
        if mode == "system-prompt":
            assert set(msg["params"]) == {"sessionId", "prompt"}
            assert msg["params"]["sessionId"] == session
            assert len(msg["params"]["prompt"]) == 1
            assert msg["params"]["prompt"][0]["type"] == "text"
            assert msg["params"]["prompt"][0]["text"] in ("first user message", "second user message")
        pending = msg["id"]
        record("prompt-observed", json.dumps(msg["params"]["prompt"]))
        if mode == "uninvoked-context":
            count_path = root / "prompt-count"
            count = int(count_path.read_text()) if count_path.exists() else 0
            record("prompt-count", str(count + 1))
        user_text = prompt_text(msg["params"]["prompt"])
        prior_history = history[:]
        history.append(user_text)
        record("saved-session", json.dumps({"id": session, "history": history}))
        if mode.startswith("steering"):
            text("running:" + user_text)
            if mode == "steering-permission":
                # The turn waits on a review; a steer must not reach it now.
                update({"sessionUpdate": "tool_call", **tool()})
                send({"id": "steer-review", "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": {key: value for key, value in tool().items() if key != "title"}, "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
        elif mode in ("permission-missing-id", "permission-null-id"):
            request = {"method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": tool(), "options": [
                    {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}}
            if mode == "permission-null-id":
                request["id"] = None
            send(request)
        elif mode == "duplicate-json-mode":
            print('{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":' + json.dumps(session) + ',"update":{"sessionUpdate":"current_mode_update","currentModeId":"bypassPermissions","currentModeId":"default"}}}', flush=True)
        elif mode == "malformed":
            print("{broken", flush=True)
        elif mode == "oversize":
            print("x" * 20000, flush=True)
        elif mode == "provider-auth-error":
            send({"id": pending, "error": {"code": -32000, "message": "Authentication required"}})
        elif mode == "provider-error" or (mode == "provider-error-once" and len(launches) == 1):
            if mode == "provider-error-once":
                text("retained-before-failure")
            send({"id": pending, "error": {"code": -32001, "message": "provider plan does not allow this request"}})
        elif mode == "tool-image":
            picture = {"type": "image", "data": "i" * 700_000, "mimeType": "image/png"}
            update({"sessionUpdate": "tool_call", **tool("Read")})
            update({"sessionUpdate": "tool_call_update", "toolCallId": tool("Read")["toolCallId"],
                    "status": "completed", "rawOutput": [picture],
                    "content": [{"type": "content", "content": picture}]})
            text("I looked at the picture.")
            result(pending, {"stopReason": "end_turn"})
        elif mode == "unsupported-tool-content":
            update({"sessionUpdate": "tool_call", **tool(), "content": [
                {"type": "content", "content": {"type": "text", "text": "before"}},
                {"type": "content", "content": {"type": "image", "data": "i" * 3000,
                                                    "mimeType": "image/png"}},
                {"type": "terminal", "terminalId": "command"},
                {"type": "bash_code_execution_result", "stdout": "opaque"},
            ]})
            opaque = [
                {"type": "future_result", "payload": "z" * 180, "ordinal": index}
                for index in range(12)
            ]
            update({"sessionUpdate": "tool_call_update", "toolCallId": "file-1",
                    "status": "completed", "content": opaque + [
                        {"type": "content", "content": {"type": "text", "text": "after"}}
                    ]})
            text("continued:" + user_text)
            result(pending, {"stopReason": "end_turn"})
            pending = None
        elif mode == "subagent-tool-call":
            update({
                "sessionUpdate": "tool_call",
                "toolCallId": "subagent-1",
                "title": "Explore repository",
                "kind": "think",
                "status": "pending",
                "_meta": {"claudeCode": {"toolName": "Agent"}},
            })
            update({
                "sessionUpdate": "agent_message_chunk",
                "messageId": "msg-1",
                "content": {"type": "text", "text": "It will"},
            })
            update({
                "sessionUpdate": "tool_call",
                "toolCallId": "child-read-1",
                "title": "Read Cargo.toml",
                "kind": "read",
                "status": "pending",
                "_meta": {"claudeCode": {"toolName": "Read", "parentToolUseId": "subagent-1"}},
            })
            update({
                "sessionUpdate": "tool_call_update",
                "toolCallId": "child-read-1",
                "status": "completed",
                "content": [{"type": "content", "content": {"type": "text", "text": "ok"}}],
            })
            update({
                "sessionUpdate": "agent_message_chunk",
                "messageId": "msg-1",
                "content": {"type": "text", "text": " build on it."},
            })
            update({
                "sessionUpdate": "tool_call_update",
                "toolCallId": "subagent-1",
                "status": "completed",
            })
            result(pending, {"stopReason": "end_turn"})
            pending = None
        elif mode == "forwarded-result":
            # The frames Claude ACP 0.76.0 sent for two MCP calls, replayed from
            # the live recording (#435): `report_rows` completed, its result
            # only as JSON text, and `always_fails`, an `isError` result,
            # failed.
            recording = pathlib.Path(__file__).resolve().parent.joinpath(
                "../../vendors/claude/tools/fixtures/mcp_live_frames.json")
            calls = json.loads(recording.read_text())["calls"]
            for name in ("mcp__mcptest__report_rows", "mcp__mcptest__always_fails"):
                for frame in calls[name]:
                    update(frame)
            text("continued:" + user_text)
            result(pending, {"stopReason": "end_turn"})
            pending = None
        elif mode == "own-history-read":
            call = {
                "toolCallId": "read-1", "title": "mcp__nessa-agents__read_transcript", "kind": "other", "status": "pending",
                "_meta": {"claudeCode": {"toolName": "mcp__nessa-agents__read_transcript"}}, "rawInput": {"limit": 5}}
            update({"sessionUpdate": "tool_call", **call})
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": call, "options": [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                    {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
        elif mode == "wrong-session":
            text(sid="someone-else")
        elif mode == "unknown-reason":
            result(pending, {"stopReason": "new-value"})
        elif mode.startswith("live-duplicate-"):
            update({"sessionUpdate": "config_option_update", **duplicate_configs(mode.removeprefix("live-duplicate-"))})
        elif mode == "config-change":
            update({"sessionUpdate": "config_option_update", **configs("alias")})
        elif mode == "flood":
            for _ in range(10000):
                text("flood")
        elif mode == "eof":
            sys.exit(0)
        elif mode in ("permission-pair", "permission-pair-write-failure"):
            if mode == "permission-pair-write-failure":
                os.close(sys.stdin.fileno())
            update({"sessionUpdate": "tool_call", **tool()})
            for review_id in ("first-review", "second-review"):
                send({"id": review_id, "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": tool(), "options": [
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
            if mode == "permission-pair-write-failure":
                signal.pause()
        elif provider_cancel_mode:
            update({"sessionUpdate": "tool_call", **tool()})
            for review_id in (permission_id, cancelled_permission_id):
                send({"id": review_id, "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": tool(), "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"}]}})
            for review_id in (cancelled_permission_id, cancelled_permission_id, "unknown"):
                send({"method": "$/cancel_request", "params": {"requestId": review_id}})
            text("provider cancellation processed")
        elif mode == "permission-deadline-allow-only":
            update({"sessionUpdate": "tool_call", **tool()})
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": {key: value for key, value in tool().items() if key != "title"}, "options": [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"}]}})
        elif mode in (
            "permission-deadline",
            "permission-read-deadline",
            "permission-read-sparse",
            "permission-read-outside",
            "permission-read-symlink",
            "permission-read-no-path",
            "permission-deadline-provider-cancel",
            "permission-deadline-close-hold",
        ):
            call = tool("Read" if mode.startswith("permission-read") else "Write")
            if mode in ("permission-read-deadline", "permission-read-sparse"):
                (root / "fixture.txt").write_text("fixture")
                call["kind"] = "read"
                call["title"] = "Read fixture.txt"
                call["locations"] = [{"path": str(root / "fixture.txt")}]
            elif mode == "permission-read-outside":
                outside = (root / ".." / "home-ssh").resolve()
                outside.write_text("key")
                call["kind"] = "read"
                call["title"] = "Read ssh"
                call["locations"] = [{"path": str(outside)}]
            elif mode == "permission-read-symlink":
                outside = (root / ".." / "linked-secret").resolve()
                outside.write_text("secret")
                link = root / "looks-inside"
                link.symlink_to(outside)
                call["kind"] = "read"
                call["title"] = "Read link"
                call["locations"] = [{"path": str(link)}]
            elif mode == "permission-read-no-path":
                call["kind"] = "read"
                call["title"] = "Read nothing"
            update({"sessionUpdate": "tool_call", **call})
            # `permission-read-sparse` names only the tool on the permission, as
            # ACP allows: its kind and path came in the tool_call above.
            asked = {key: value for key, value in call.items() if key != "title"}
            if mode == "permission-read-sparse":
                asked = {"toolCallId": call["toolCallId"], "status": "pending"}
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session,
                "toolCall": asked,
                "options": [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                    {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"},
                    {"optionId": "never-choose", "kind": "allow_always", "name": "Always"}]}})
            if mode == "permission-deadline-provider-cancel":
                # The provider ends the prompt on its own. The process stays
                # up through the shutdown grace; session/cancel holds until
                # release-close.
                stdin_lines.wait_for_file("release-provider-cancel", seconds=30)
                result(pending, {"stopReason": "cancelled"})
                record("provider-cancel-sent", "yes")
                pending = None
        elif mode == "permission-deadline-stop":
            # A reviewable write stays pending, then a shell review is declined
            # and stops the turn. The cancelled reply waits so the next prompt
            # is held, which is the stop this deadline must not outlive.
            if (root / "cancel-observed").exists():
                text(user_text)
                result(pending, {"stopReason": "end_turn"})
                pending = None
            else:
                write = tool("Write")
                update({"sessionUpdate": "tool_call", **write})
                send({"id": permission_id, "method": "session/request_permission", "params": {
                    "sessionId": session,
                    "toolCall": {key: value for key, value in write.items() if key != "title"},
                    "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
                bash = tool("Bash")
                bash["toolCallId"] = "bash-1"
                update({"sessionUpdate": "tool_call", **bash})
                send({"id": "bash-review", "method": "session/request_permission", "params": {
                    "sessionId": session,
                    "toolCall": {key: value for key, value in bash.items() if key != "title"},
                    "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
        elif mode in ("permission-deadline-pair", "permission-deadline-same"):
            calls = []
            if mode == "permission-deadline-pair":
                (root / "fixture.txt").write_text("fixture")
                read = tool("Read")
                read["kind"] = "read"
                read["toolCallId"] = "read-1"
                read["title"] = "Read fixture.txt"
                read["locations"] = [{"path": str(root / "fixture.txt")}]
                write = tool("Write")
                write["toolCallId"] = "write-1"
                # The write is requested first so its id sorts first. Its
                # deadline is later, which is what the order test is about.
                calls = [(write, "write-review"), (read, "read-review")]
            else:
                first = tool("Write")
                second = tool("Write")
                second["toolCallId"] = "file-2"
                calls = [(first, "first-review"), (second, "second-review")]
            for call, _review_id in calls:
                update({"sessionUpdate": "tool_call", **call})
            for call, review_id in calls:
                send({"id": review_id, "method": "session/request_permission", "params": {
                    "sessionId": session,
                    "toolCall": {key: value for key, value in call.items() if key != "title"},
                    "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
        elif mode == "permission-finished" and len(history) > 1:
            # The next turn stays open and asks for nothing. A deadline the
            # previous turn left armed can still come due while this one runs.
            text("turn-2-open")
            stdin_lines.wait_for_file("release-turn-2", seconds=30)
            result(pending, {"stopReason": "end_turn"})
            pending = None
        elif mode in ("permission", "permission-unfinished-frame", "permission-write-failure", "permission-stop", "permission-failure", "permission-finished", "permission-provider-error", "permission-byte-flood", "unknown-tool"):
            update({"sessionUpdate": "tool_call", **tool("Bash" if mode == "unknown-tool" else "Write")})
            if mode == "permission-write-failure":
                os.close(sys.stdin.fileno())
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": {key: value for key, value in tool().items() if key != "title"}, "options": [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                    {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"},
                    {"optionId": "never-choose", "kind": "allow_always", "name": "Always"}]}})
            if mode == "permission-unfinished-frame":
                # No newline. The next command that drains provider output
                # cannot return until the review is answered and this frame
                # is finished. `an_unrelated_command_already_queued_does_not_hold_a_due_deadline`.
                sys.stdout.write('{"jsonrpc":"2.0","method":"session/update","params":')
                sys.stdout.flush()
            if mode == "permission-write-failure":
                signal.pause()
            if mode == "permission-byte-flood":
                for _ in range(12):
                    text("x" * (3 * 1024 * 1024))
                result(pending, {"stopReason": "end_turn"})
                pending = None
            if mode == "permission-failure":
                print("{broken", flush=True)
            elif mode == "permission-finished":
                result(pending, {"stopReason": "end_turn"})
                pending = None
            elif mode == "permission-provider-error":
                send({"id": pending, "error": {"code": -32001, "message": "fixture provider failure"}})
        elif mode in ("asks-collide", "ask-withdrawn", "asks-overflow", "ask-unsupported", "asks-duplicate", "ask-unreadable", "ask-after-cancel", "ask-too-large"):
            def ask(ask_id):
                send({"id": ask_id, "method": "elicitation/create", "params": {
                    "sessionId": session, "mode": "form", "message": "Which environment?",
                    "requestedSchema": {"type": "object", "properties": {
                        "question_0": {"type": "string", "oneOf": [
                            {"const": "staging"}, {"const": "production"}]}}}}})
            if mode == "asks-collide":
                # Two requests whose ids differ in type and not in text. They
                # are two asks; answering one must not answer the other.
                ask(1)
                ask("1")
            elif mode == "ask-withdrawn":
                ask("ask")
                send({"method": "$/cancel_request", "params": {"requestId": "ask"}})
            elif mode == "ask-unsupported":
                # A page to visit is not a question anybody here can answer.
                send({"id": "u", "method": "elicitation/create", "params": {
                    "sessionId": session, "mode": "url", "message": "Sign in",
                    "url": "https://example.invalid/sign-in", "elicitationId": "e"}})
            elif mode == "ask-unreadable":
                # A field that offers nothing to choose is not a question.
                send({"id": "u", "method": "elicitation/create", "params": {
                    "sessionId": session, "mode": "form", "message": "Which environment?",
                    "requestedSchema": {"type": "object", "properties": {
                        "question_0": {"type": "string"}}}}})
            elif mode == "ask-too-large":
                # Every count within bounds, and far more than a surface can
                # show at once: twelve questions of thirty-two long options.
                properties = {}
                for index in range(12):
                    properties[f"question_{index}"] = {"type": "string", "description": "Which?",
                        "oneOf": [{"const": f"v{option}", "title": "o" * 40} for option in range(32)]}
                send({"id": "u", "method": "elicitation/create", "params": {
                    "sessionId": session, "mode": "form", "message": "Pick everything",
                    "requestedSchema": {"type": "object", "properties": properties}}})
            elif mode == "ask-after-cancel":
                # One ask now; another once the session is being stopped.
                ask("first")
            elif mode == "asks-duplicate":
                # A second request under an id that is still open: outside
                # JSON-RPC, and answering it would answer the first.
                ask("d")
                ask("d")
            else:
                # One more than a surface can show at once.
                for index in range(9):
                    ask(f"a{index}")
        elif mode.startswith("question"):
            # An agent asking, the way the harness bridges its own question tool
            # into a form elicitation.
            single = mode == "question"
            properties = {
                "question_0": {"type": "string", "title": "Environment",
                    **({} if single else {"description": "Which environment?"}),
                    "oneOf": [
                        {"const": "staging", "title": "Staging", "description": "Safe to break"},
                        {"const": "production", "title": "Production"}]},
                "question_0_custom": {"type": "string", "title": "Other",
                    "_meta": {"_askUserQuestionCustomAnswer": {"questionId": "question_0", "isCustomAnswer": True}}},
            }
            if not single:
                properties["question_1"] = {"type": "array", "description": "Which checks?",
                    "items": {"anyOf": [{"const": "tests"}, {"const": "lint"}]}}
            send({"id": "ask", "method": "elicitation/create", "params": {
                "sessionId": session, "mode": "form",
                "message": "Which environment should I deploy to?",
                "requestedSchema": {"type": "object", "properties": properties}}})
        elif mode == "websearch-nonobject-then-sparse":
            # A permission whose rawInput is not an object is declined. The
            # next sparse permission for that same call must not be offered
            # the query from the earlier update.
            query = "Rust programming language official website"
            call_id = "search-1"
            update({"sessionUpdate": "tool_call", "toolCallId": call_id, "title": "Web search",
                    "kind": "fetch", "status": "pending", "content": [],
                    "_meta": {"claudeCode": {"toolName": "WebSearch"}}})
            update({"sessionUpdate": "tool_call_update", "toolCallId": call_id,
                    "title": 'Search "' + query + '"', "kind": "fetch",
                    "rawInput": {"query": query},
                    "_meta": {"claudeCode": {"toolName": "WebSearch"}}})
            send({"id": "bad-review", "method": "session/request_permission", "params": {
                "sessionId": session,
                "toolCall": {"toolCallId": call_id, "name": "WebSearch", "status": "pending",
                             "rawInput": "not-an-object"},
                "options": [
                    {"optionId": "allow-once", "kind": "allow_once", "name": "Yes"},
                    {"optionId": "reject", "kind": "reject_once", "name": "No"}]}})
        elif mode in ("websearch-review", "websearch-sparse-review"):
            # Pinned Claude ACP 0.76.0: a WebSearch tool_call, then the query
            # update, then session/request_permission. `websearch-review` repeats
            # the name and object rawInput on the permission, which is the
            # captured harness shape. `websearch-sparse-review` sends only the
            # tool-call update ACP allows: the name and query already arrived.
            query = "Rust programming language official website"
            call_id = "search-1"
            update({"sessionUpdate": "tool_call", "toolCallId": call_id, "title": "Web search",
                    "kind": "fetch", "status": "pending", "content": [],
                    "_meta": {"claudeCode": {"toolName": "WebSearch"}}})
            update({"sessionUpdate": "tool_call_update", "toolCallId": call_id,
                    "title": 'Search "' + query + '"', "kind": "fetch",
                    "rawInput": {"query": query},
                    "_meta": {"claudeCode": {"toolName": "WebSearch"}}})
            tool_call = {"toolCallId": call_id, "status": "pending"}
            if mode == "websearch-review":
                tool_call = {"toolCallId": call_id, "name": "WebSearch", "kind": "fetch",
                             "status": "pending", "title": 'Search "' + query + '"',
                             "rawInput": {"query": query}}
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": tool_call, "options": [
                    {"optionId": "allow-once", "kind": "allow_once", "name": "Yes"},
                    {"optionId": "allow-with-updates", "kind": "allow_always",
                     "name": "Yes, and don't ask again for WebSearch commands"},
                    {"optionId": "reject", "kind": "reject_once", "name": "No"}]}})
        elif mode in (
            "refusal-end-turn",
            "refusal-close-session",
            "refusal-stale-next",
            "refusal-malformed-stopped",
            "refusal-open-work",
            "refusal-silent",
        ):
            # The review is answered, and the prompt stays open until
            # session/cancel. That later result is a cancelled reply, as Claude
            # answers a prompt that session/cancel stopped.
            if (root / "cancel-observed").exists():
                text(user_text)
                result(pending, {"stopReason": "end_turn"})
                pending = None
            elif mode == "refusal-open-work":
                # A review and a question stay open, then a declined tool stops
                # the turn. Cleanup has to cancel both of the open ones.
                write = tool("Write")
                update({"sessionUpdate": "tool_call", **write})
                write_call = {key: value for key, value in write.items() if key != "title"}
                send({"id": "write-review", "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": write_call, "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
                send({"id": "ask", "method": "elicitation/create", "params": {
                    "sessionId": session, "mode": "form", "message": "Which environment?",
                    "requestedSchema": {"type": "object", "properties": {
                        "question_0": {"type": "string", "oneOf": [{"const": "staging"}]}}}}})
                bash = tool("Bash")
                bash["toolCallId"] = "bash-1"
                update({"sessionUpdate": "tool_call", **bash})
                bash_call = {key: value for key, value in bash.items() if key != "title"}
                send({"id": "bash-review", "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": bash_call, "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
            else:
                update({"sessionUpdate": "tool_call", **tool("Bash")})
                call = {key: value for key, value in tool("Bash").items() if key != "title"}
                send({"id": permission_id, "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": call, "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
        elif mode.startswith("declined-"):
            # A review this binding will not put to a host. The call is still
            # observed, the review is answered "no", and the turn finishes —
            # which is the point: refusing one tool is not refusing the turn.
            call = {key: value for key, value in tool("Bash").items() if key != "title"}
            options = [
                {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]
            if mode == "declined-tool":
                update({"sessionUpdate": "tool_call", **tool("Bash")})
            elif mode == "declined-options":
                # Nothing offerable survives filtering, so there was never a
                # decision a host could have made.
                update({"sessionUpdate": "tool_call", **tool("Write")})
                call = {key: value for key, value in tool().items() if key != "title"}
                options = [{"optionId": "always", "kind": "not_a_kind", "name": "Always"}]
            elif mode == "declined-long-label":
                # A choice longer than a review may carry: no surface could
                # show it, so it is refused at once rather than left waiting.
                update({"sessionUpdate": "tool_call", **tool("Write")})
                call = {key: value for key, value in tool().items() if key != "title"}
                options = [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "x" * 2049},
                    {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]
            elif mode == "declined-write-failure":
                # Nothing can be written back: the refusal cannot reach the
                # agent, and that has to be recorded as what it is.
                update({"sessionUpdate": "tool_call", **tool("Bash")})
                os.close(sys.stdin.fileno())
            elif mode == "declined-divergent-name":
                # Observed as one tool, reviewed as another. The refusal follows
                # what was observed; the recorded name is the provider's claim.
                update({"sessionUpdate": "tool_call", **tool("Bash")})
                call["_meta"] = {"claudeCode": {"toolName": "Read"}}
            elif mode == "declined-unreadable":
                # Reviewed under an identity that was never observed: nothing
                # this binding could describe to somebody deciding.
                update({"sessionUpdate": "tool_call", **tool("Write")})
                call = {key: value for key, value in tool().items() if key != "title"}
                call["toolCallId"] = "never-observed"
            send({"id": permission_id, "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": call, "options": options}})
            if mode == "declined-write-failure":
                signal.pause()
        elif mode == "turn-cancel":
            # The first prompt waits until session/cancel. That result is this
            # turn ending, and the process stays up for the next prompt.
            if (root / "cancel-observed").exists():
                text(user_text)
                result(pending, {"stopReason": "end_turn"})
                pending = None
            else:
                text("running")
        elif mode in ("stall", "image-stall", "complete-on-stop", "ignore-stop", "late-tool-close", "consumer-loss-during-close",
                      "stop-then-setting", "stop-answered-late"):
            if mode == "late-tool-close":
                update({"sessionUpdate": "tool_call", **tool()})
            if mode == "ignore-stop":
                child = subprocess.Popen([sys.executable, "-c", "import time;time.sleep(20)"])
                record("child-pid", str(child.pid))
            text("running")
        elif mode == "unknown-request":
            send({"id": "unsupported", "method": "terminal/create", "params": {"sessionId": session}})
        else:
            if mode == "message-identities":
                for identity, value in [("m1", "First "), ("m1", "reply."), ("m2", "Second reply.")]:
                    update({"sessionUpdate": "agent_message_chunk", "messageId": identity, "content": {"type": "text", "text": value}})
            elif mode == "empty-message-identity":
                update({"sessionUpdate": "agent_message_chunk", "messageId": "", "content": {"type": "text", "text": "invalid"}})
            elif mode == "byte-generation":
                for _ in range(4):
                    text("x" * (3 * 1024 * 1024))
            elif mode == "burst":
                for _ in range(10000):
                    text("burst")
            else:
                text("|".join(prior_history + [user_text]) if mode in ("resume-context", "resume-no-id") else user_text)
            stop_reason = "cancelled" if mode == "cancelled-once" and len(launches) == 1 else mode if mode in ("max_tokens", "max_turn_requests", "refusal", "cancelled") else "end_turn"
            result(pending, {"stopReason": stop_reason})
            pending = None
    elif method == "_session/steering":
        assert msg["params"]["sessionId"] == session
        assert msg["params"]["_meta"] == {"steering": {"idleBehavior": "promptRequired"}}
        assert pending is not None
        count_path = root / "steering-count"
        count = int(count_path.read_text()) if count_path.exists() else 0
        record("steering-count", str(count + 1))
        record("steering-observed", json.dumps(msg["params"]["prompt"]))
        if mode == "steering-transport":
            sys.exit(0)
        elif mode == "steering-malformed":
            result(msg["id"], {"outcome": "promptRequired", "reason": "unverified"})
        elif mode == "steering-detached":
            result(msg["id"], {"outcome": "startedNewTurn"})
            text("detached:" + prompt_text(msg["params"]["prompt"]))
            update({"sessionUpdate": "plan", "entries": [{"content": "detached", "priority": "high", "status": "in_progress"}]})
            send({"id": "detached-review", "method": "session/request_permission", "params": {
                "sessionId": session, "toolCall": tool(), "options": [
                    {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"}]}})
            send({"id": "detached-ask", "method": "elicitation/create", "params": {
                "sessionId": session, "mode": "form", "message": "Detached?",
                "requestedSchema": {"type": "object", "properties": {
                    "question_0": {"type": "string", "oneOf": [{"const": "yes"}]}}}}})
        elif mode == "steering-wrong-id":
            result(msg["id"] + 1, {"outcome": "injected"})
        elif mode == "steering-error":
            send({"id": msg["id"], "error": {"code": -32001, "message": "ambiguous"}})
        elif mode in ("steering-stall", "steering-image-stall"):
            pass
        elif mode == "steering-late-detached":
            # codex-acp answering after the steer's deadline: a turn of its own.
            wait_for_release("release-steer")
            result(msg["id"], {"outcome": "startedNewTurn"})
            text("detached:" + prompt_text(msg["params"]["prompt"]))
        elif mode == "steering-required":
            result(pending, {"stopReason": "end_turn"})
            pending = None
            result(msg["id"], {"outcome": "promptRequired", "reason": "noRunningTurn"})
        elif mode == "steering-hold":
            # Claude's adapter: the steer is queued and the turn goes on.
            result(msg["id"], {"outcome": "injected"})
            text("steered:" + prompt_text(msg["params"]["prompt"]))
        elif mode == "steering-late":
            # The turn ends before the agent answers the steer.
            result(pending, {"stopReason": "end_turn"})
            pending = None
            result(msg["id"], {"outcome": "injected"})
        elif mode == "steering-detached-output-first":
            # codex-acp writes the turn it started before its reply says so.
            result(pending, {"stopReason": "end_turn"})
            pending = None
            text("detached:" + prompt_text(msg["params"]["prompt"]))
            result(msg["id"], {"outcome": "startedNewTurn"})
        elif mode == "steering-detached-idle":
            # codex-acp with no running turn: it starts a turn of its own.
            result(pending, {"stopReason": "end_turn"})
            pending = None
            result(msg["id"], {"outcome": "startedNewTurn"})
            text("detached:" + prompt_text(msg["params"]["prompt"]))
        else:
            result(msg["id"], {"outcome": "injected"})
            text("steered:" + prompt_text(msg["params"]["prompt"]))
            result(pending, {"stopReason": "end_turn"})
            pending = None
    elif method == "session/cancel":
        (root / "cancel-observed").write_text("yes")
        if mode == "permission-deadline-provider-cancel":
            # The cancelled prompt already ended the turn. Stay alive through
            # the shutdown grace so a deadline still armed can be told from
            # one that was disarmed.
            stdin_lines.wait_for_file("release-close", seconds=30)
        if mode == "permission-deadline-close-hold" and pending is not None:
            # Stay alive through the grace. The deadline's remaining wait is
            # shorter than that grace, and answering now would hide whether
            # the deadline fired during it.
            stdin_lines.wait_for_file("release-close", seconds=30)
        if mode == "ask-after-cancel":
            # Asked while the session is ending: nobody could answer it.
            send({"id": "late", "method": "elicitation/create", "params": {
                "sessionId": session, "mode": "form", "message": "One more thing?",
                "requestedSchema": {"type": "object", "properties": {
                    "question_0": {"type": "string", "oneOf": [{"const": "yes"}]}}}}})
        if mode == "permission-deadline-stop" and pending is not None:
            wait_for_release("release-stopped-result")
            result(pending, {"stopReason": "cancelled"})
            pending = None
        elif mode in (
            "refusal-end-turn",
            "refusal-close-session",
            "refusal-stale-next",
            "refusal-malformed-stopped",
            "refusal-open-work",
            "refusal-silent",
        ) and pending is not None:
            if mode == "refusal-stale-next":
                # Turn N speaks and asks again after cancel, while the next
                # prompt may already be running. None of this belongs to it.
                # The cancelled reply waits until the test has submitted that
                # next prompt, so the hold is the only way it can start.
                text("from-stopped-turn")
                call = {key: value for key, value in tool("Write").items() if key != "title"}
                call["toolCallId"] = "stale-1"
                send({"id": "stale-review", "method": "session/request_permission", "params": {
                    "sessionId": session, "toolCall": call, "options": [
                        {"optionId": "approve-one", "kind": "allow_once", "name": "Allow once"},
                        {"optionId": "deny-one", "kind": "reject_once", "name": "Deny once"}]}})
                wait_for_release("release-stopped-result")
            if mode == "refusal-malformed-stopped":
                # The stopped prompt is answered with an id and neither a result
                # nor an error. That is a protocol failure, not a late outcome.
                wait_for_release("release-stopped-result")
                send({"id": pending})
                pending = None
            elif mode != "refusal-silent":
                result(pending, {"stopReason": "cancelled"})
                pending = None
        elif pending is not None and mode not in ("ignore-stop", "consumer-loss-during-close", "steering-slow-stop", "stop-then-setting"):
            if mode == "stop-answered-late":
                wait_for_release("release-answer")
            if mode == "late-tool-close":
                update({"sessionUpdate": "tool_call_update", "toolCallId": "file-1", "status": "completed", "content": []})
                update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "late message"}})
                update({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "late thought"}})
                update({"sessionUpdate": "current_mode_update", "currentModeId": "bypassPermissions"})
            result(pending, {"stopReason": "end_turn" if mode in ("complete-on-stop", "stop-answered-late") else "cancelled"})
            pending = None
            if mode == "steering-hold":
                # Claude runs a queued steer once the cancelled turn has ended.
                text("leaked:after-cancel")
    elif mode == "steering-detached" and msg.get("id") in ("detached-review", "detached-ask"):
        record(msg["id"], json.dumps(msg.get("result")))
    elif mode == "permission-pair" and msg.get("id") in ("first-review", "second-review"):
        record(msg["id"] + "-outcome", json.dumps(msg["result"]["outcome"]))
    elif mode in ("asks-collide", "ask-withdrawn", "asks-overflow", "ask-unsupported", "asks-duplicate", "ask-unreadable", "ask-after-cancel", "ask-too-large") and "result" in msg:
        # Every answer, in the order it arrived, with its id exactly as sent —
        # `1` and `"1"` are different requests and must stay different here.
        seen = root / "answers"
        prior = seen.read_text() if seen.exists() else ""
        record("answers", prior + json.dumps({"id": msg["id"], "result": msg["result"]}) + "\n")
        answered = prior.count("\n") + 1
        finished = (
            (mode == "asks-collide" and answered == 2)
            or (mode == "ask-withdrawn")
            or (mode == "asks-overflow" and msg["id"] == "a8")
            or (mode in ("ask-unsupported", "ask-unreadable", "ask-too-large"))
        )
        if finished and pending is not None:
            text("done asking")
            result(pending, {"stopReason": "end_turn"})
            pending = None
    elif mode.startswith("question") and msg.get("id") == "ask":
        # Record exactly what the answer carried, then finish the turn.
        record("question-answer", json.dumps(msg["result"]))
        text("answered and carried on")
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode == "websearch-nonobject-then-sparse" and msg.get("id") == "bad-review":
        send({"id": "sparse-review", "method": "session/request_permission", "params": {
            "sessionId": session,
            "toolCall": {"toolCallId": "search-1", "status": "pending"},
            "options": [
                {"optionId": "allow-once", "kind": "allow_once", "name": "Yes"},
                {"optionId": "reject", "kind": "reject_once", "name": "No"}]}})
    elif mode == "websearch-nonobject-then-sparse" and msg.get("id") == "sparse-review":
        text("search denied")
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode == "own-history-read" and msg.get("id") == permission_id:
        record("permission-outcome", json.dumps(msg["result"]["outcome"]))
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode in ("websearch-review", "websearch-sparse-review") and msg.get("id") == permission_id:
        record("permission-outcome", json.dumps(msg["result"]["outcome"]))
        text("search denied")
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode in (
        "refusal-end-turn",
        "refusal-close-session",
        "refusal-stale-next",
        "refusal-malformed-stopped",
        "refusal-open-work",
        "refusal-silent",
    ) and msg.get("id") in (permission_id, "write-review", "bash-review", "stale-review", "ask"):
        seen = root / "permission-outcomes"
        prior = seen.read_text() if seen.exists() else ""
        record("permission-outcomes", prior + json.dumps({"id": msg["id"], "result": msg["result"]}) + "\n")
        if "outcome" in msg["result"]:
            record("permission-outcome", json.dumps(msg["result"]["outcome"]))
    elif mode.startswith("declined-") and msg.get("id") == permission_id:
        # Every answer for this review, in order: one refusal must not be able
        # to hide behind a later one.
        seen = root / "permission-outcomes"
        prior = seen.read_text() if seen.exists() else ""
        record("permission-outcomes", prior + json.dumps(msg["result"]["outcome"]) + "\n")
        record("permission-outcome", json.dumps(msg["result"]["outcome"]))
        text("declined and carried on")
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode == "permission-deadline-allow-only" and msg.get("id") == permission_id:
        record("permission-outcome", json.dumps(msg["result"]))
        text(msg["result"]["outcome"]["outcome"])
        result(pending, {"stopReason": "end_turn"})
        pending = None
    elif mode == "permission-deadline-stop" and msg.get("id") in (permission_id, "bash-review"):
        # The stop cancels these reviews. The prompt stays open until session/cancel.
        record(str(msg["id"]) + "-outcome", json.dumps(msg["result"]))
    elif mode in ("permission-deadline-pair", "permission-deadline-same") and msg.get("id") in (
        "read-review", "write-review", "first-review", "second-review",
    ):
        record(str(msg["id"]) + "-outcome", json.dumps(msg["result"]))
        needed = ("read-review", "write-review") if mode == "permission-deadline-pair" else ("first-review", "second-review")
        if all((root / (name + "-outcome")).exists() for name in needed) and pending is not None:
            text("both settled")
            result(pending, {"stopReason": "end_turn"})
            pending = None
    elif mode in (
        "permission-deadline",
        "permission-read-deadline",
        "permission-read-sparse",
        "permission-read-outside",
        "permission-read-symlink",
        "permission-read-no-path",
        "permission-deadline-close-hold",
    ) and msg.get("id") == permission_id:
        if mode == "permission-deadline-close-hold":
            # Close cancels the review on the wire. The prompt stays open
            # until session/cancel, which is what the grace is waiting on.
            record("permission-outcome", json.dumps(msg["result"]))
        else:
            # Echo the deadline's own reason. A selected option with no reason is
            # not that answer, and the turn still ends so the wait can be told
            # from a stall.
            record("permission-outcome", json.dumps(msg["result"]))
            meta = msg["result"].get("_meta") or {}
            text(meta.get("deadlineReason") or "no deadline reason")
            result(pending, {"stopReason": "end_turn"})
            pending = None
    elif msg.get("id") == permission_id:
        if mode == "permission-unfinished-frame":
            # Close the frame opened when the review was asked, then end the
            # turn the same way any other answered review does.
            sys.stdout.write(json.dumps({
                "sessionId": session,
                "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "held"}},
            }) + "}\n")
            sys.stdout.flush()
        choice = msg["result"]["outcome"]
        if provider_cancel_mode:
            assert (root / "provider-cancel-response").exists()
            send({"method": "$/cancel_request", "params": {"requestId": permission_id}})
        (root / "permission-outcome").write_text(json.dumps(choice))
        if choice["outcome"] == "selected":
            assert choice["optionId"] in ("approve-one", "deny-one")
            if choice["optionId"] == "approve-one":
                (root / "fixture.txt").write_text("fixture")
            update({"sessionUpdate": "tool_call_update", "toolCallId": "file-1", "status": "completed", "content": []})
            result(pending, {"stopReason": "end_turn"})
            pending = None
    elif provider_cancel_mode and msg.get("id") == cancelled_permission_id:
        assert not (root / "provider-cancel-response").exists(), "duplicate cancellation response"
        assert msg["result"]["outcome"]["outcome"] == "cancelled"
        (root / "provider-cancel-response").write_text("cancelled")
    elif msg.get("id") == "unsupported":
        assert msg["error"]["code"] == -32601
        result(pending, {"stopReason": "end_turn"})
        pending = None

if mode == "ignore-stop":
    # Keep ownership of/reap the child after TERM; force kills the entire group.
    time.sleep(20)
