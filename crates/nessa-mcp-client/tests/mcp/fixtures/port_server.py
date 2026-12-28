"""One MCP server on both transports, for the shared port tests (port.rs).

On stdio by default; with --http it serves streamable HTTP on a free loopback
port and writes `port:<n>` to stderr. What it does is chosen by the tool called:

echo     answers with its arguments
fail     answers with a JSON-RPC error
slow     never answers
gone     the server goes away without answering
huge     answers with more than the client takes in one message
garbled  answers with a result that is not an object
told     answers with the tools whose calls it was told are cancelled, and how
         many calls of `slow` it has had
locked   over HTTP, answers only a request that carries the bearer `fresh`
"""
import json
import os
import sys
import threading

TOOLS = ["echo", "fail", "slow", "gone", "huge", "garbled", "told", "locked"]
PAGE = "ui://port/page.html"
HUGE = 17 * 1024 * 1024
calls = {}
cancelled = []


def listed(name):
    tool = {"name": name, "inputSchema": {"type": "object"}}
    if name == "echo":
        tool["_meta"] = {"ui": {"resourceUri": PAGE}}
    if name == "slow":
        tool["_meta"] = {"ui": {"visibility": ["model"]}}
    return tool


def reply(message):
    """The whole answer to `message`, or None for none."""
    method = message.get("method")
    params = message.get("params") or {}
    if method == "notifications/cancelled":
        cancelled.append(calls.get(params.get("requestId")))
    if "id" not in message or not method:
        return None
    answer = {"jsonrpc": "2.0", "id": message["id"]}
    if method == "initialize":
        answer["result"] = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}},
                            "serverInfo": {"name": "port", "version": "1"}}
    elif method == "tools/list":
        answer["result"] = {"tools": [listed(name) for name in TOOLS]}
    elif method == "resources/read":
        if params.get("uri") == PAGE:
            answer["result"] = {"contents": [{"uri": PAGE, "mimeType": "text/html;profile=mcp-app",
                                              "text": "<p>page</p>"}]}
        else:
            answer["error"] = {"code": -32002, "message": "Resource not found"}
    elif method == "tools/call":
        name = params.get("name")
        calls[message["id"]] = name
        if name in ("slow", "gone"):
            return None
        if name == "fail":
            answer["error"] = {"code": -32000, "message": "the tool failed"}
        elif name == "huge":
            answer["result"] = {"content": [{"type": "text", "text": "x" * HUGE}]}
        elif name == "garbled":
            answer["result"] = "not an object"
        elif name == "told":
            answer["result"] = {"content": [], "structuredContent": {"cancelled": cancelled,
                                                                  "slow": list(calls.values()).count("slow")}}
        else:
            answer["result"] = {"content": [], "structuredContent": params.get("arguments")}
    else:
        answer["error"] = {"code": -32601, "message": "unknown method"}
    return answer


def tool(message):
    return (message.get("params") or {}).get("name") if message.get("method") == "tools/call" else None


def stdio():
    for line in sys.stdin:
        message = json.loads(line)
        answer = reply(message)
        if tool(message) == "gone":
            os._exit(0)
        if answer is None:
            continue
        try:
            sys.stdout.write(json.dumps(answer) + "\n")
            sys.stdout.flush()
        except BrokenPipeError:
            # The client refused an answer partway and stopped reading.
            os._exit(0)


def http():
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_):
            pass

        def answered(self, status, body=b"", kind="application/json", headers=()):
            self.send_response(status)
            for name, value in headers:
                self.send_header(name, value)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(body)
            self.close_connection = True

        def do_GET(self):
            self.answered(405)

        def do_DELETE(self):
            self.answered(200)

        def do_POST(self):
            message = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            name = tool(message)
            if name == "locked" and self.headers.get("Authorization") != "Bearer fresh":
                return self.answered(401, headers=[("WWW-Authenticate", 'Bearer realm="port"')])
            answer = reply(message)
            if name == "gone":
                # Taken, then nothing: whether it was carried out is unknown.
                self.close_connection = True
                return None
            if name == "slow":
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Connection", "close")
                self.end_headers()
                self.wfile.flush()
                # Holds the connection until the client closes it.
                self.connection.recv(1)
                return None
            if answer is None:
                return self.answered(202)
            headers = [("Mcp-Session-Id", os.urandom(8).hex())] if message["method"] == "initialize" else []
            return self.answered(200, json.dumps(answer).encode(), headers=headers)

    class Server(ThreadingHTTPServer):
        daemon_threads = True

        def handle_error(self, *_):
            pass

    server = Server(("127.0.0.1", 0), Handler)
    sys.stderr.write("port:%d\n" % server.server_address[1])
    sys.stderr.flush()
    threading.Thread(target=lambda: (sys.stdin.read(), os._exit(0)), daemon=True).start()
    server.serve_forever()


http() if "--http" in sys.argv else stdio()
