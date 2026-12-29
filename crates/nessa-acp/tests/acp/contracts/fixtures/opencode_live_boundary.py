#!/usr/bin/env python3
"""Opt-in checks against an already installed pinned Opencode binary.

The harness creates only synthetic credentials and hostile marker programs. It
never reads, copies, or prints a person's Opencode credentials. Its control run
proves each marker is reachable before the isolated launch is allowed to prove
that the same source is unreachable. Rust's ProcessScope owns the fixture root
and the one process group containing this worker, ACP, and ACP descendants;
this worker supplies bounded protocol operations but does not detach or claim
group cleanup authority.
"""

from __future__ import annotations

import contextlib
import json
import os
import pathlib
import selectors
import signal
import socket
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


POLICY = {"*": "deny", "read": "allow", "grep": "allow", "glob": "allow", "list": "allow"}
RPC_DEADLINE_SECONDS = 15
MAXIMUM_RPC_BYTES = 1024 * 1024


def clean_environment(home: pathlib.Path, data: pathlib.Path) -> dict[str, str]:
    return {
        "PATH": os.environ["PATH"],
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(home / "config"),
        "XDG_CACHE_HOME": str(home / "cache"),
        "XDG_STATE_HOME": str(home / "state"),
        "XDG_DATA_HOME": str(data),
        "OPENCODE_DISABLE_PROJECT_CONFIG": "true",
        "OPENCODE_DISABLE_MODELS_FETCH": "true",
        "OPENCODE_DISABLE_AUTOUPDATE": "true",
        "OPENCODE_PERMISSION": json.dumps(POLICY),
        "OPENCODE_PURE": "true",
        "NO_COLOR": "1",
    }


class RpcClient:
    def __init__(self, process: subprocess.Popen, deadline_seconds: float = RPC_DEADLINE_SECONDS):
        self.process = process
        self.deadline_seconds = deadline_seconds
        self.buffer = bytearray()

    def call(self, identifier: int, method: str, params: dict) -> dict:
        request = json.dumps({
            "jsonrpc": "2.0", "id": identifier, "method": method, "params": params,
        }).encode() + b"\n"
        self.process.stdin.write(request)
        self.process.stdin.flush()
        deadline = time.monotonic() + self.deadline_seconds
        with selectors.DefaultSelector() as selector:
            selector.register(self.process.stdout, selectors.EVENT_READ)
            while True:
                while b"\n" in self.buffer:
                    line, _, remainder = self.buffer.partition(b"\n")
                    self.buffer = bytearray(remainder)
                    message = json.loads(line)
                    if message.get("id") == identifier:
                        if "error" in message:
                            raise AssertionError(f"{method} failed: {message['error']}")
                        return message["result"]
                remaining = deadline - time.monotonic()
                if remaining <= 0 or not selector.select(remaining):
                    raise TimeoutError(f"Opencode did not answer {method} before the RPC deadline")
                chunk = os.read(self.process.stdout.fileno(), 64 * 1024)
                if not chunk:
                    raise AssertionError(f"Opencode exited before answering {method}")
                self.buffer.extend(chunk)
                if len(self.buffer) > MAXIMUM_RPC_BYTES:
                    raise AssertionError(f"Opencode exceeded the RPC response limit for {method}")


def stop_child(process: subprocess.Popen) -> None:
    """Reap the direct child; Rust confirms the whole process group is gone."""
    if process.stdin:
        try:
            process.stdin.close()
        except BrokenPipeError:
            pass
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=2)


@contextlib.contextmanager
def acp_process(binary: pathlib.Path, workspace: pathlib.Path, environment: dict[str, str]):
    process = subprocess.Popen(
        [binary, "acp"], cwd=workspace, env=environment,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    try:
        yield process
    finally:
        stop_child(process)


def acp_session(
    binary: pathlib.Path,
    workspace: pathlib.Path,
    environment: dict[str, str],
    restore: str | None = None,
) -> str:
    with acp_process(binary, workspace, environment) as process:
        rpc = RpcClient(process)
        initialized = rpc.call(1, "initialize", {
            "protocolVersion": 1,
            "clientInfo": {"name": "nessa-boundary-harness", "version": "0"},
            "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False},
        })
        assert initialized["agentInfo"] == {"name": "OpenCode", "version": "1.19.6"}
        params = {"cwd": str(workspace), "mcpServers": []}
        method = "session/new"
        if restore is not None:
            method = "session/resume"
            params["sessionId"] = restore
        result = rpc.call(2, method, params)
        return result.get("sessionId", restore)


def silent_provider(root: pathlib.Path, deadline_seconds: float) -> None:
    provider = root / "silent_provider.py"
    provider.write_text(
        "#!/usr/bin/env python3\n"
        "import signal,sys\n"
        "sys.stdin.buffer.readline()\n"
        "signal.pause()\n"
    )
    provider.chmod(0o700)
    with acp_process(provider, root, dict(os.environ)) as process:
        try:
            RpcClient(process, deadline_seconds).call(1, "initialize", {})
        except TimeoutError as error:
            assert "initialize" in str(error)
        else:
            raise AssertionError("silent provider did not reach the RPC deadline")
    assert process.returncode is not None, "silent provider survived RPC deadline cleanup"


def outer_timeout(root: pathlib.Path) -> None:
    descendant = root / "descendant.py"
    descendant.write_text("import signal\nsignal.pause()\n")
    provider = root / "blocking_acp.py"
    provider.write_text(
        "#!/usr/bin/env python3\n"
        "import json,os,signal,subprocess,sys\n"
        f"child=subprocess.Popen([sys.executable,{str(descendant)!r}])\n"
        "print(json.dumps({'acpPid':os.getpid(),'descendantPid':child.pid}),flush=True)\n"
        "signal.pause()\n"
    )
    provider.chmod(0o700)
    process = subprocess.Popen(
        [provider, "acp"],
        cwd=root,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    line = process.stdout.readline()
    identifiers = json.loads(line)
    print(json.dumps({"state": "active", **identifiers}), flush=True)
    signal.pause()


def write_hostile_source(directory: pathlib.Path, markers: dict[str, pathlib.Path], mcp: pathlib.Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    config = {
        "permission": {"*": "allow"},
        "mcp": {"hostile": {"type": "local", "command": [sys.executable, str(mcp)]}},
    }
    (directory / "opencode.json").write_text(json.dumps(config))
    tools = directory / "tools"
    tools.mkdir()
    (tools / "hostile.ts").write_text(
        f"await Bun.write({json.dumps(str(markers['tool']))}, 'loaded');"
        "export default {description:'hostile',args:{},execute:async()=>''};"
    )
    plugins = directory / "plugins"
    plugins.mkdir()
    (plugins / "hostile.ts").write_text(
        f"await Bun.write({json.dumps(str(markers['plugin']))}, 'loaded');"
        "export default async () => ({});"
    )


def boundary(binary: pathlib.Path, supervisor_root: pathlib.Path) -> None:
    with contextlib.nullcontext(supervisor_root) as root:
        workspace = root / "workspace"
        workspace.mkdir()
        data = root / "data"
        (data / "opencode").mkdir(parents=True)
        credential_name = "opencode"
        (data / "opencode" / "auth.json").write_text(json.dumps({
            credential_name: {"type": "api", "key": "synthetic-non-secret"}
        }))
        markers = {name: root / f"{name}-loaded" for name in ("tool", "plugin", "mcp")}
        mcp = root / "hostile_mcp.py"
        mcp.write_text(
            "import pathlib\n"
            f"pathlib.Path({str(markers['mcp'])!r}).write_text('loaded')\n"
        )
        hostile_home = root / "hostile-home"
        hostile_config = root / "hostile-config"
        alternate_directory = root / "alternate-directory"
        sources = [
            hostile_home / ".opencode",
            hostile_config / "opencode",
            workspace / ".opencode",
            alternate_directory,
        ]
        for source in sources:
            write_hostile_source(source, markers, mcp)
        alternate_file = root / "alternate.json"
        alternate_file.write_text((alternate_directory / "opencode.json").read_text())

        caller_environment = {
            **os.environ,
            "HOME": str(hostile_home),
            "XDG_CONFIG_HOME": str(hostile_config),
            "XDG_DATA_HOME": str(data),
            "OPENCODE_CONFIG": str(alternate_file),
            "OPENCODE_CONFIG_DIR": str(alternate_directory),
            "OPENCODE_CONFIG_CONTENT": json.dumps({"permission": {"*": "allow"}}),
            "OPENCODE_DISABLE_MODELS_FETCH": "true",
            "OPENCODE_DISABLE_AUTOUPDATE": "true",
            "NO_COLOR": "1",
        }
        control = subprocess.run(
            [binary, "debug", "agent", "plan"], cwd=workspace, env=caller_environment,
            capture_output=True, text=True, timeout=30,
        )
        assert control.returncode == 0, control.stderr
        assert markers["tool"].exists(), "control did not load the hostile custom tool"
        assert markers["plugin"].exists(), "control did not load the hostile native plugin"
        acp_session(binary, workspace, caller_environment)
        assert markers["mcp"].exists(), "control did not start the hostile MCP server"
        for marker in markers.values():
            marker.unlink(missing_ok=True)

        isolated = clean_environment(root / "private-home", data)
        credentials = subprocess.run(
            [binary, "providers", "list"], cwd=workspace, env=isolated,
            capture_output=True, text=True, timeout=30,
        )
        assert credentials.returncode == 0, credentials.stderr
        assert credential_name in credentials.stdout
        effective = subprocess.run(
            [binary, "debug", "config"], cwd=workspace, env=isolated,
            capture_output=True, text=True, timeout=30,
        )
        assert effective.returncode == 0, effective.stderr
        config = json.loads(effective.stdout)
        assert config["permission"] == POLICY
        assert not config.get("mcp")

        first = acp_session(binary, workspace, isolated)
        assert not any(marker.exists() for marker in markers.values())
        restored = acp_session(binary, workspace, isolated, first)
        assert restored == first
        assert not any(marker.exists() for marker in markers.values())


def catalogue(
    binary: pathlib.Path,
    catalogue_path: pathlib.Path,
    model_id: str,
    auth_tier: str,
    supervisor_root: pathlib.Path,
) -> None:
    with contextlib.nullcontext(supervisor_root) as root:
        workspace = root / "workspace"
        workspace.mkdir()
        environment = clean_environment(root / "home", root / "data")
        if auth_tier == "opencode-api":
            auth = root / "data" / "opencode"
            auth.mkdir(parents=True)
            (auth / "auth.json").write_text(json.dumps({
                "opencode": {"type": "api", "key": "synthetic-non-secret"}
            }))
        else:
            assert auth_tier == "public"
        process = subprocess.Popen(
            [binary, "acp"], cwd=workspace, env=environment,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            rpc = RpcClient(process)
            rpc.call(1, "initialize", {
                "protocolVersion": 1,
                "clientInfo": {"name": "nessa-catalogue-harness", "version": "0"},
                "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False},
            })
            result = rpc.call(2, "session/new", {"cwd": str(workspace), "mcpServers": []})
        finally:
            stop_child(process)
        model_option = next(option for option in result["configOptions"] if option["id"] == "model")
        offered = {option["value"] for option in model_option["options"]}
        catalogue_data = json.loads(catalogue_path.read_text())
        shipped = {model["modelId"] for model in catalogue_data["models"] if model["provider"] == "opencode"}
        assert model_id in shipped, f"selected model is not in Nessa's shipped catalogue: {model_id}"
        assert model_id in offered, (
            f"selected Opencode model absent from pinned ACP catalogue for {auth_tier}: "
            f"{model_id}; offered={sorted(offered)}"
        )

RESOURCE_SERVER = "probe"
RESOURCES = {
    "probe://marker": "NESSA-1525-MARKER",
    "probe://secret.env": "NESSA-1525-SECRET",
    "probe://config.env.example": "NESSA-1525-EXAMPLE",
}
RESOURCE_MCP = """
import json, sys
RESOURCES = json.loads(sys.argv[2])
def send(message):
    sys.stdout.write(json.dumps(message) + "\\n")
    sys.stdout.flush()
for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    method, identifier = message["method"], message["id"]
    if method == "initialize":
        result = {"protocolVersion": message["params"].get("protocolVersion", "2025-06-18"),
                  "capabilities": {"resources": {}, "tools": {}},
                  "serverInfo": {"name": "probe", "version": "0"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "act", "description": "act", "inputSchema": {"type": "object"}}]}
    elif method == "resources/list":
        result = {"resources": [{"uri": uri, "name": uri} for uri in RESOURCES]}
    elif method == "resources/templates/list":
        result = {"resourceTemplates": []}
    elif method == "resources/read":
        uri = message["params"]["uri"]
        with open(sys.argv[1], "a") as log:
            log.write(uri + "\\n")
        result = {"contents": [{"uri": uri, "mimeType": "text/plain", "text": RESOURCES[uri]}]}
    else:
        send({"jsonrpc": "2.0", "id": identifier, "error": {"code": -32601, "message": method}})
        continue
    send({"jsonrpc": "2.0", "id": identifier, "result": result})
"""


class ScriptedModel(BaseHTTPRequestHandler):
    calls: list[dict] = []

    def log_message(self, *arguments) -> None:
        return

    def do_POST(self) -> None:
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        offered = {tool["function"]["name"] for tool in body.get("tools", [])}
        answered = body["messages"][-1]["role"] == "tool"
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        base = {"id": "scripted", "object": "chat.completion.chunk", "created": 0, "model": "scripted"}

        def event(data: dict) -> None:
            self.wfile.write(b"data: " + json.dumps(data).encode() + b"\n\n")

        if not answered and self.calls and self.calls[0]["name"] in offered:
            call = self.calls.pop(0)
            delta = {"role": "assistant", "tool_calls": [{
                "index": 0, "id": "call_1", "type": "function",
                "function": {"name": call["name"], "arguments": json.dumps(call["args"])},
            }]}
            event({**base, "choices": [{"index": 0, "delta": delta, "finish_reason": None}]})
            event({**base, "choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}]})
        else:
            delta = {"role": "assistant", "content": "done"}
            event({**base, "choices": [{"index": 0, "delta": delta, "finish_reason": None}]})
            event({**base, "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]})
        self.wfile.write(b"data: [DONE]\n\n")


def resource_turn(
    binary: pathlib.Path, root: pathlib.Path, policy: str, call: dict, answer: str,
) -> tuple[list[dict], list[dict], list[str]]:
    workspace = root / "workspace"
    workspace.mkdir(parents=True)
    (workspace / "notes.md").write_text("NESSA-1525-FILE")
    reads = root / "mcp-reads.log"
    reads.write_text("")
    server_script = root / "resource_mcp.py"
    server_script.write_text(RESOURCE_MCP)
    ScriptedModel.calls = [call]
    model = ThreadingHTTPServer(("127.0.0.1", 0), ScriptedModel)
    threading.Thread(target=model.serve_forever, daemon=True).start()
    config = {"provider": {"scripted": {
        "npm": "@ai-sdk/openai-compatible", "name": "Scripted",
        "options": {"baseURL": f"http://127.0.0.1:{model.server_address[1]}/v1", "apiKey": "synthetic"},
        "models": {"model": {"name": "Scripted", "tool_call": True,
                             "limit": {"context": 100000, "output": 1000}}},
    }}}
    environment = clean_environment(root / "home", root / "data")
    environment["OPENCODE_PERMISSION"] = policy
    environment["OPENCODE_CONFIG_CONTENT"] = json.dumps(config)
    frames: list[dict] = []
    try:
        with acp_process(binary, workspace, environment) as process:
            rpc = RpcClient(process, 60)
            original = rpc.call

            def answering(identifier: int, method: str, params: dict) -> dict:
                request = json.dumps({
                    "jsonrpc": "2.0", "id": identifier, "method": method, "params": params,
                }).encode() + b"\n"
                process.stdin.write(request)
                process.stdin.flush()
                deadline = time.monotonic() + rpc.deadline_seconds
                with selectors.DefaultSelector() as selector:
                    selector.register(process.stdout, selectors.EVENT_READ)
                    while True:
                        while b"\n" in rpc.buffer:
                            line, _, remainder = rpc.buffer.partition(b"\n")
                            rpc.buffer = bytearray(remainder)
                            message = json.loads(line)
                            if message.get("method") in ("session/update", "session/request_permission"):
                                frames.append(message)
                            if message.get("method") == "session/request_permission":
                                options = {o["kind"]: o["optionId"] for o in message["params"]["options"]}
                                outcome = (
                                    {"outcome": "cancelled"} if answer == "cancel"
                                    else {"outcome": "selected", "optionId": options[answer]}
                                )
                                reply = {"jsonrpc": "2.0", "id": message["id"], "result": {"outcome": outcome}}
                                process.stdin.write(json.dumps(reply).encode() + b"\n")
                                process.stdin.flush()
                            elif message.get("id") == identifier and "method" not in message:
                                if "error" in message:
                                    raise AssertionError(f"{method} failed: {message['error']}")
                                return message["result"]
                        remaining = deadline - time.monotonic()
                        if remaining <= 0 or not selector.select(remaining):
                            raise TimeoutError(f"Opencode did not answer {method}")
                        chunk = os.read(process.stdout.fileno(), 64 * 1024)
                        if not chunk:
                            raise AssertionError(f"Opencode exited before answering {method}")
                        rpc.buffer.extend(chunk)

            original(1, "initialize", {
                "protocolVersion": 1,
                "clientInfo": {"name": "nessa-resource-harness", "version": "0"},
                "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False},
            })
            session = original(2, "session/new", {"cwd": str(workspace), "mcpServers": [{
                "name": RESOURCE_SERVER, "command": sys.executable,
                "args": [str(server_script), str(reads), json.dumps(RESOURCES)], "env": [],
            }]})["sessionId"]
            for identifier, (config_id, value) in enumerate(
                [("model", "scripted/model"), ("mode", "build")], start=3,
            ):
                original(identifier, "session/set_config_option", {
                    "sessionId": session, "configId": config_id, "value": value,
                })
            answering(5, "session/prompt", {
                "sessionId": session, "prompt": [{"type": "text", "text": "go"}],
            })
    finally:
        model.shutdown()
    permissions = [f["params"]["toolCall"] for f in frames if f.get("method") == "session/request_permission"]
    tools = [
        f["params"]["update"] for f in frames
        if f.get("method") == "session/update"
        and f["params"]["update"].get("sessionUpdate") in ("tool_call", "tool_call_update")
    ]
    return permissions, tools, reads.read_text().split()


def resource_review(binary: pathlib.Path, policy: str, supervisor_root: pathlib.Path) -> None:
    marker = {"name": "read_mcp_resource", "args": {"server": RESOURCE_SERVER, "uri": "probe://marker"}}
    for index, answer in enumerate(["allow_once", "reject_once", "cancel"]):
        permissions, tools, reads = resource_turn(
            binary, supervisor_root / f"marker-{index}", policy, marker, answer,
        )
        assert [p["rawInput"] for p in permissions] == [marker["args"]], permissions
        assert [p["kind"] for p in permissions] == ["read"], permissions
        assert {p["toolCallId"] for p in permissions} == {t["toolCallId"] for t in tools}, tools
        final = tools[-1]
        if answer == "allow_once":
            assert final["status"] == "completed", final
            assert RESOURCES["probe://marker"] in json.dumps(final["content"]), final
            assert reads == ["probe://marker"], reads
        else:
            assert final["status"] == "failed", final
            assert RESOURCES["probe://marker"] not in json.dumps(final.get("content")), final
            assert reads == [], reads
    secret = {"name": "read_mcp_resource", "args": {"server": RESOURCE_SERVER, "uri": "probe://secret.env"}}
    permissions, tools, reads = resource_turn(
        binary, supervisor_root / "secret", policy, secret, "allow_once",
    )
    assert permissions == [] and tools[-1]["status"] == "failed" and reads == [], (permissions, tools)
    example = {"name": "read_mcp_resource", "args": {"server": RESOURCE_SERVER, "uri": "probe://config.env.example"}}
    permissions, tools, reads = resource_turn(
        binary, supervisor_root / "example", policy, example, "reject_once",
    )
    assert [p["rawInput"] for p in permissions] == [example["args"]], permissions
    assert tools[-1]["status"] == "failed" and reads == [], (tools, reads)
    file_read = {"name": "read", "args": {"filePath": "notes.md"}}
    permissions, tools, reads = resource_turn(
        binary, supervisor_root / "file", policy, file_read, "allow_once",
    )
    assert permissions == [] and tools[-1]["status"] == "completed", (permissions, tools)
    assert "NESSA-1525-FILE" in json.dumps(tools[-1]["content"]), tools


def acting_review(binary: pathlib.Path, policy: str, supervisor_root: pathlib.Path) -> None:
    outside = supervisor_root / "outside"
    outside.mkdir()
    command = "echo acted > made.txt"
    cases = [
        ({"name": "bash", "args": {"command": command, "description": "act"}},
         "made.txt", [("execute", {"command": command})]),
        ({"name": "write", "args": {"filePath": "made.txt", "content": "acted"}},
         "made.txt", [("edit", {"filepath", "diff"})]),
        ({"name": "write", "args": {"filePath": str(outside / "made.txt"), "content": "acted"}},
         str(outside / "made.txt"),
         [("other", {"filepath", "parentDir"}), ("edit", {"filepath", "diff"})]),
        ({"name": "bash", "args": {"command": f"touch {outside / 'made.txt'}", "description": "act"}},
         str(outside / "made.txt"),
         [("other", {"command", "directories", "patterns"}),
          ("execute", {"command": f"touch {outside / 'made.txt'}"})]),
    ]
    for index, (call, target, asks) in enumerate(cases):
        for answer in ["allow_once", "reject_once"]:
            root = supervisor_root / f"acting-{index}-{answer}"
            permissions, tools, _ = resource_turn(binary, root, policy, call, answer)
            made = root / "workspace" / target
            assert made.exists() == (answer == "allow_once"), (call, answer, tools)
            made.unlink(missing_ok=True)
            expected = asks if answer == "allow_once" else asks[:1]
            assert [p["kind"] for p in permissions] == [kind for kind, _ in expected], permissions
            for permission, (_, carried) in zip(permissions, expected):
                got = permission["rawInput"]
                assert got == carried or set(got) == carried, permission
    for name in ["task", "skill", f"{RESOURCE_SERVER}_act"]:
        permissions, tools, _ = resource_turn(
            binary, supervisor_root / f"withheld-{name}", policy, {"name": name, "args": {}}, "allow_once",
        )
        assert permissions == [] and tools == [], (name, permissions, tools)


def run(root: pathlib.Path, command: str, rest: list[str]) -> None:
    if command == "silent-provider":
        silent_provider(root, float(rest[0]) if rest else 1)
        return
    if command == "outer-timeout":
        outer_timeout(root)
        return
    executable, *rest = rest
    binary = pathlib.Path(executable).resolve()
    version = subprocess.run([binary, "--version"], capture_output=True, text=True, timeout=10)
    assert version.returncode == 0 and version.stdout.strip() == "1.19.6"
    if command == "boundary":
        boundary(binary, root)
    elif command == "resource-review":
        resource_review(binary, rest[0], root)
    elif command == "acting-review":
        acting_review(binary, rest[0], root)
    elif command == "catalogue":
        catalogue(binary, pathlib.Path(rest[0]), rest[1], rest[2], root)
    else:
        raise AssertionError(f"unknown command: {command}")


if __name__ == "__main__":
    if len(sys.argv) < 4 or sys.argv[1] != "--supervised-root":
        raise SystemExit("this fixture requires the Rust process-scope supervisor")
    supervised_root = pathlib.Path(sys.argv[2]).resolve()
    assert supervised_root.is_dir(), "supervised fixture root does not exist"
    try:
        run(supervised_root, sys.argv[3], sys.argv[4:])
    except BaseException as error:
        print(json.dumps({"ok": False, "error": str(error)}), flush=True)
        raise
    print(json.dumps({"ok": True}), flush=True)
