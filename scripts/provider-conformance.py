import argparse
import json
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time
import uuid
from contextlib import closing, contextmanager
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from jsonschema import Draft202012Validator
from referencing import Registry, Resource
from websockets.sync.client import connect

ROOT = Path(__file__).resolve().parents[1]
PRODUCT = json.loads((ROOT / "protocol/product/v1.json").read_text())
WIRE = Draft202012Validator(
    json.loads((ROOT / "protocol/providers/v1.json").read_text()),
    registry=Registry().with_resource(PRODUCT["$id"], Resource.from_contents(PRODUCT)),
)
FIXTURE = ROOT / "crates/nessa-gateway/tests/providers/board.py"
SCOPE = "synthetic-team-42"
PROJECT = {"projectId": "default"}
BOARD = {**PROJECT, "providerSourceVersion": 1}
MARKDOWN = "Retry **uploads** with `backoff`."
SECRET = "synthetic-" + uuid.uuid4().hex


def github_comments(count, parent):
    return [
        dict(
            id=i, node_id=f"IC-{i}", user={"login": f"reader-{i}"},
            body=f"**Note {i}**", issue_url=parent,
        )
        for i in range(1, count + 1)
    ]


class Github(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def parse_request(self):
        if not super().parse_request():
            return False
        self.server.methods.add(self.command)
        return True

    def do_GET(self):
        offset = 0
        assert self.headers["Authorization"] == "Bearer " + SECRET
        mode = self.server.mode
        url = urlsplit(self.path)
        status = {"revoked": 401, "limited": 429}.get(mode, 200)
        multiple = mode in ("comments-many", "comments-short", "comments-limited")
        count = 1000 if mode == "comments-bound" else 101 if multiple else 2
        if status != 200:
            body = {"message": SECRET}
        elif url.path == "/repositories/42":
            renamed = mode in ("rename-partial", "rename", "move")
            name = "demo/renamed" if renamed else "demo/project"
            body = dict(
                id=43 if mode == "replaced" else 42,
                full_name="other/project" if mode == "transfer" else name,
                visibility="private" if mode == "private" else "public",
                private=mode == "private",
            )
        elif url.path in ("/repositories/42/issues/1/comments", "/repositories/42/issues/9/comments"):
            query = parse_qs(url.query)
            page = int(query["page"][0])
            size = int(query["per_page"][0])
            self.server.comment_pages.append((mode, page))
            base = f"http://127.0.0.1:{self.server.server_port}"
            parent = base + url.path.removesuffix("/comments")
            body = github_comments(count, parent)[(page - 1) * size : page * size]
            if mode == "comments-parent":
                body[1]["issue_url"] = base + "/repositories/42/issues/9"
            if mode == "comments-reorder":
                body.reverse()
            if mode == "comments-shift":
                self.server.mode = "shifted"
            if mode == "comments-escaped":
                body[1]["body"] = "\n" * 32768
            if mode == "comments-withdraw":
                self.server.mode = "private"
            if mode == "comments-large":
                body[1]["body"] = "α" * 32768
            if mode == "comments-duplicate":
                body[1]["node_id"] = body[0]["node_id"]
            if mode == "comment-edit":
                body[1]["body"] = "Edited"
            if page == 2 and mode == "comments-short":
                body = []
            if page == 2 and mode == "comments-limited":
                status, body = 429, {"message": SECRET}
        else:
            assert url.path == "/repositories/42/issues"
            query = parse_qs(url.query)
            rows = [
                dict(
                    number=i,
                    node_id=f"id-{i}",
                    title=f"Card {i}",
                    state="open",
                    body=None,
                    comments=0,
                    labels=[],
                    state_reason=None,
                    updated_at="2026-11-29T22:10:00Z" if i == 1 else "2026-11-29T22:17:00Z",
                )
                for i in range(1, 8)
            ]
            rows[0].update(
                title="Original",
                body="Edited" if mode == "body-edit" else MARKDOWN,
                labels=[{"name": "reliability"}],
                comments=count,
                reactions={"+1": 3},
            )
            if mode == "comments-missing":
                del rows[0]["comments"]
            if mode in ("comments-short", "comments-limited"):
                rows[0]["updated_at"] = "2026-11-29T22:17:00Z"
            if mode == "shifted":
                rows[0]["node_id"] = "different-issue"
            rows[-1]["title"] = "Next"
            if mode in ("first", "body-edit"):
                rows = rows[:1]
            if mode == "move":
                rows[0].update(number=9, title="Moved", updated_at="2026-11-29T22:18:00Z")
                rows.append(dict(rows[0], node_id="new", number=1, title="Replacement", comments=0))
            since = None
            if "since" in query:
                since = datetime.fromisoformat(query["since"][0])
                rows = [row for row in rows if datetime.fromisoformat(row["updated_at"]) > since]
            self.server.pages.append((mode, since, int(query["page"][0])))
            size = int(query["per_page"][0])
            offset = (int(query["page"][0]) - 1) * size
            body = rows[offset : offset + size]
        payload = json.dumps(body).encode()
        if mode in ("partial", "rename-partial") and offset > 0:
            payload = b'[{"number":6},'
        self.send_response_only(status)
        self.send_header(
            "Date",
            "Sun, 29 Nov 2026 22:18:29 GMT"
            if mode == "move"
            else "Sun, 29 Nov 2026 22:16:29 GMT"
            if mode in ("first", "body-edit")
            else "Sun, 29 Nov 2026 22:17:29 GMT",
        )
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(payload)


def distinct_members(pairs):
    value = dict(pairs)
    assert len(value) == len(pairs)
    return value


def check_wire(
    program, scope, expected=None, *, challenge=None, writable=False, partial=False, failure=None
):
    request = dict(v=1, id="test", direction="request", op="open", body=dict(scope=scope))
    frames = [request]
    if challenge:
        op, body = challenge
        frames.append(dict(v=1, id="challenge", direction="request", op=op, body=body))
    result = subprocess.run(
        [program],
        cwd=program.parent,
        env={},
        capture_output=True,
        input="".join(json.dumps(frame) + "\n" for frame in frames),
        encoding="utf-8",
        check=True,
        timeout=10,
    )
    assert not result.stderr and SECRET not in result.stdout
    lines = result.stdout.split("\n")
    if partial:
        assert lines[-1] and not result.stdout.endswith("\n")
        lines[-1] += "}"
    else:
        assert lines.pop() == ""
    assert len(lines) == len(frames)
    for line, frame in zip(lines, frames, strict=True):
        assert len(line.encode()) < 1024 * 1024
        reply = json.loads(line, object_pairs_hook=distinct_members)
        assert WIRE.is_valid(reply) and type(reply["v"]) is int
        assert reply["id"] == frame["id"]
        error = expected if frame["op"] == "open" else failure
        if error:
            assert reply["direction"] == "failure" and reply["code"] == error
        elif frame["op"] in ("open", "changed", "read"):
            assert reply["direction"] == "reply" and reply["op"] == frame["op"]
            assert reply["classification"] == "shareable"
            if frame["op"] != "open":
                return reply["body"]
            capabilities = ["poll", "read"] + (["writeBack"] if writable else [])
            assert sorted(reply["body"]["capabilities"]) == capabilities
        else:
            assert reply["direction"] == "failure" and reply["code"] == "unsupported"


def check_github_read(http, program, scope, checkpoint, card, call):
    ((handle, descriptor),) = checkpoint["descriptors"].items()
    key = dict(handle=handle, version=descriptor["active"]["version"], continuation=None)
    frame = check_wire(program, scope, challenge=("read", key))
    assert frame["next"] is None
    issue = json.loads(bytes.fromhex(frame["data"]), object_pairs_hook=distinct_members)
    WIRE.evolve(schema={"$ref": "#/$defs/issue"}).validate(issue)
    assert issue["body"] == MARKDOWN
    assert issue["comments"] == [
        dict(comment="IC-1", author="reader-1", body="**Note 1**"),
        dict(comment="IC-2", author="reader-2", body="**Note 2**"),
    ]
    assert card["title"] == issue["title"] and card["labels"] == ["reliability"]
    assert not {"comments", "reactions", "body"}.intersection(card)
    assert json.loads(card["native"]) == dict(state="open", reason=None, projectStatus=None)
    for mode, error in [
        ("body-edit", "conflict"),
        ("comment-edit", "conflict"),
        ("comments-missing", "unavailable"),
        ("comments-bound", "unavailable"),
        ("comments-large", "unavailable"),
        ("comments-duplicate", "unavailable"),
        ("comments-parent", "unavailable"),
        ("comments-reorder", "unavailable"),
        ("comments-escaped", "unavailable"),
        ("comments-shift", "unavailable"),
        ("comments-withdraw", "revoked"),
        ("comments-short", "unavailable"),
        ("comments-limited", "rateLimited"),
    ]:
        http.mode = mode
        check_wire(program, scope, challenge=("read", key), failure=error)
        http.mode = mode
        call("issue.list", BOARD, error="issues_unavailable")
        if mode.startswith("comments-"):
            http.mode = mode
            check_wire(program, scope, challenge=("changed", {"cursor": None}), failure=error)
        if mode in ("comments-short", "comments-limited"):
            assert (mode, 2) in http.comment_pages
    assert ("comments-bound", 1) not in http.comment_pages
    http.mode = "comments-many"
    page = check_wire(program, scope, challenge=("changed", {"cursor": None}))
    first = next(change for change in page["changes"] if change["handle"] == handle)
    many = check_wire(program, scope, challenge=("read", dict(key, version=first["version"])))
    comments = json.loads(bytes.fromhex(many["data"]))["comments"]
    assert [item["comment"] for item in comments] == [f"IC-{i}" for i in range(1, 102)]
    http.mode = "first"
    assert call("issue.list", BOARD)["providerBoard"]["issues"] == [card]
    print("PASS GitHub versioned issue comments, ordered paging and failed reads")


def check_github_writes_off(program, scope, checkpoint, card):
    ((handle, descriptor),) = checkpoint["descriptors"].items()
    assert descriptor["id"] == card["issueId"]
    workflow = dict(state="done", native=card["native"], labels=card["labels"])
    close = dict(
        operation="close",
        handle=handle,
        expectedVersion=descriptor["active"]["version"],
        edit=dict(kind="workflow", workflow=workflow),
    )
    comment = dict(operation="comment", handle=handle, edit=dict(kind="comment", body="Synthetic"))
    for op, body in (("mutate", close), ("receipt", {"operation": "close"}), ("append", comment)):
        check_wire(program, scope, challenge=(op, body))


@contextmanager
def gateway(binary, opts, port):
    process = subprocess.Popen([binary, "server"], **opts)
    try:
        for _ in range(150):
            assert process.poll() is None
            try:
                ws = connect(f"ws://127.0.0.1:{port}/session", proxy=None, open_timeout=5)
                break
            except ConnectionRefusedError:
                time.sleep(0.1)
        else:
            raise TimeoutError
        with ws:

            def receive():
                raw = ws.recv(timeout=15)
                assert SECRET not in raw
                return json.loads(raw)

            def call(method, params, *, error=None):
                key = uuid.uuid4().hex
                ws.send(json.dumps(dict(type="req", id=key, method=method, params=params)))
                deadline = time.monotonic() + 20
                while time.monotonic() < deadline:
                    message = receive()
                    if message["type"] == "res":
                        break
                else:
                    raise TimeoutError(method)
                assert message["id"] == key and message["ok"] is (error is None), method
                if error:
                    assert message["error"]["code"] == error
                    assert "payload" not in message
                return message.get("payload")

            nonce = receive()["payload"]["nonce"]
            who = call(
                "session.authenticate",
                dict(
                    minVersion=1,
                    maxVersion=1,
                    nonce=nonce,
                    credential=(opts["cwd"] / "owner.token").read_text().strip(),
                    client=dict(id="probe"),
                    surface=dict(kind="desktop", instance="probe"),
                ),
            )
            yield who, call
    finally:
        process.terminate()
        process.wait(timeout=20)


def store(data):
    path = next(data.glob("**/conversations/issues.sqlite3"))
    return closing(sqlite3.connect(path))


def saved(data):
    with store(data) as db:
        (checkpoint,) = db.execute(
            "SELECT provider_checkpoint FROM project_sources WHERE project='default'"
        ).fetchone()
        receipts = {op for (op,) in db.execute("SELECT operation FROM provider_receipts")}
    return json.loads(checkpoint), receipts


def addresses(checkpoint):
    return {item["id"]: item["active"]["item"] for item in checkpoint["descriptors"].values()}


def prepare(root, binaries, http, fixture, scope):
    program = root / "adapter"
    if http:
        http.pages = []
        http.comment_pages = []
        http.methods = set()
        scope = "repository-42"
        program.symlink_to(binaries / "nessa-github-issue-provider")
        fixture = root / "github-fixture.json"
        fixture.write_text(
            json.dumps(dict(repository=42, credential=SECRET, port=http.server_port))
        )
        fixture.chmod(0o600)
    else:
        shutil.copyfile(fixture, program)
        shutil.copyfile(ROOT / "protocol/providers/vectors.json", root / "vectors.json")
        program.chmod(0o700)

    data = root / "data"
    (data / "home").mkdir(parents=True)
    (data / "workspace").mkdir()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(
        HOME=str(data / "home"),
        PATH="/usr/bin:/bin",
        NESSA_STAGE="ci",
        NESSA_PORT=str(port),
        NESSA_DATA_DIR=str(data),
        NESSA_INSTANCE="eval",
    )
    env.update({k + "_API_KEY": "signed-out" for k in ["ANTHROPIC", "OPENCODE", "KIRO"]})
    opts = dict(cwd=data, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    binary = binaries / "nessa"
    subprocess.run(
        [binary, "auth", "init", "--local", "--owner-token-file", data / "owner.token"],
        check=True,
        timeout=30,
        **opts,
    )
    with gateway(binary, opts, port) as (who, _):
        env.update(
            NESSA_ISSUE_PROVIDER_INSTANCE=str(uuid.uuid4()),
            NESSA_ISSUE_PROVIDER_ID="contract",
            NESSA_ISSUE_PROVIDER_PROJECT="default",
            NESSA_ISSUE_PROVIDER_PROGRAM=str(program),
            NESSA_ISSUE_PROVIDER_SCOPE=scope,
            NESSA_ISSUE_PROVIDER_PRINCIPAL=who["principalId"],
            NESSA_ISSUE_PROVIDER_ORGANIZATION=who["organizationId"],
        )

    return scope, program, opts, port


def check_write_denial(root, program, scope, call, issue):
    (root / "upstream").write_text("v1")
    (root / "scenario").write_text("close-ok")
    check_wire(program, scope, writable=True)
    (card,) = call("issue.list", BOARD)["providerBoard"]["issues"]
    token = card.pop("closeToken")
    assert token and card == issue
    params = dict(**BOARD, issueId=issue["issueId"], closeToken=token)
    call("providers.closeIssue", params, error="forbidden")
    assert not (root / "dispatch").exists()
    assert (root / "upstream").read_text() == "v1"


def poll(root, binaries, http, *, fixture=FIXTURE, scope=SCOPE, denial=False):
    scope, program, opts, port = prepare(root, binaries, http, fixture, scope)
    binary = binaries / "nessa"
    data = opts["cwd"]
    faults = {"revoked": "revoked", "limited": "rateLimited"}
    checkpoint, previous, receipts = None, {}, set()
    if http:
        faults.update(replaced="revoked", private="revoked")
    comment_faults = ["comments-short", "comments-limited"] if http else []
    sync_failures = {*faults, *comment_faults, "partial", "transfer", "rename-partial", "rollback"}
    modes = ["first", *faults, *comment_faults, "partial", "rollback", "resume"]
    if http:
        modes.extend(["transfer", "rename-partial", "rename"])
    modes.append("move")
    for mode in modes:
        print(scope, mode, flush=True)
        if http:
            http.mode = mode
        else:
            (root / "scenario").write_text("contract-" + mode)
        if mode in ("rollback", "resume"):
            with store(data) as db:
                if mode == "rollback":
                    db.execute(
                        "CREATE TRIGGER interrupt AFTER INSERT ON provider_receipts BEGIN SELECT RAISE(ABORT,'injected'); END"
                    )
                else:
                    db.execute("DROP TRIGGER interrupt")
        if not http and mode in ("partial", "rollback", "resume"):
            page = check_wire(
                program,
                scope,
                challenge=("changed", {"cursor": checkpoint["cursor"]}),
                partial=mode == "partial",
            )
            if mode == "partial":
                replay = page
            else:
                assert page == replay
        else:
            check_wire(program, scope, faults.get(mode))
        with gateway(binary, opts, port) as (_, call):
            if mode == "first":
                source = dict(kind="provider", providerId="contract")
                call("issue.setSource", dict(**PROJECT, source=source, sourceVersion=0))
            else:
                assert saved(data) == (checkpoint, receipts)
            if mode in sync_failures:
                call("issue.sync", BOARD, error="issues_unavailable")
                if mode in faults or mode in ("transfer", "rename-partial"):
                    call("issue.list", BOARD, error="issues_unavailable")
                assert saved(data) == (checkpoint, receipts)
                continue
            status = call("issue.sync", BOARD)["status"]
            paging = mode == "first" and not http
            assert status["lastOutcome"] == ("paging" if paging else "complete")
            listing = call("issue.list", BOARD)["providerBoard"]
            assert listing["more"] == paging
            assert all("closeToken" not in item for item in listing["issues"])
            cards = {item["title"]: item["issueId"] for item in listing["issues"]}
            assert len(cards) == len(set(cards.values())) == len(listing["issues"])
            current, committed = saved(data)
            assert receipts < committed and len(committed) == len(receipts) + 1
            if mode == "first":
                assert set(cards) == {"Original"}
                if not http and fixture.resolve() == FIXTURE:
                    (root / "scenario").write_text("restricted-read")
                    call("issue.list", BOARD, error="issues_unavailable")
                    assert (root / "read-restricted-read").exists()
                    (root / "scenario").write_text("contract-first")
                    assert call("issue.list", BOARD)["providerBoard"] == listing
                if denial:
                    check_write_denial(root, program, scope, call, listing["issues"][0])
                if http:
                    card = listing["issues"][0]
                    check_github_read(http, program, scope, current, card, call)
                    check_github_writes_off(program, scope, current, card)
            else:
                assert current["cursor"] != checkpoint["cursor"]
                if mode == "resume":
                    assert cards["Original"] == previous["Original"] and "Next" in cards
                    expected = {"Original", "Next"}
                    if http:
                        expected.update(f"Card {i}" for i in range(2, 7))
                    else:
                        assert current["cursor"] == replay["cursor"] and replay["more"] is False
                        (change,) = replay["changes"]
                        target = current["descriptors"][change["handle"]]
                        assert target["id"] == cards["Next"]
                        assert change == dict(
                            kind="put",
                            contentKind="issue",
                            handle=change["handle"],
                            version=target["active"]["version"],
                            address=dict(scope=scope, item=target["active"]["item"]),
                        )
                    assert set(cards) == expected
                elif mode == "rename":
                    assert cards == previous
                    for handle, old in checkpoint["descriptors"].items():
                        new = current["descriptors"][handle]
                        assert new["id"] == old["id"]
                        assert new["active"]["version"] != old["active"]["version"]
                        name, number = old["active"]["item"].split("#")
                        assert name == "demo/project"
                        assert new["active"]["item"] == f"demo/renamed#{number}"
                else:
                    assert cards["Replacement"] not in previous.values()
                    original = previous.pop("Original")
                    assert cards == {
                        **previous,
                        "Moved": original,
                        "Replacement": cards["Replacement"],
                    }
                    before = addresses(checkpoint)
                    after = addresses(current)
                    assert after[original] != before[original]
                    assert after[cards["Replacement"]] == before[original]
            checkpoint, receipts = current, committed
            previous = cards
    if http:
        assert http.methods == {"GET"}, http.methods
        retries = ("partial", "rollback", "resume")
        watermarks = {
            since for mode, since, _ in http.pages if mode in retries and since is not None
        }
        assert len(watermarks) == 1, http.pages
        saved_since = watermarks.pop()
        assert datetime.fromisoformat("2026-11-29T22:10:00Z") <= saved_since
        for mode in retries:
            assert (mode, saved_since, 2) in http.pages, http.pages
        for mode in ("rename-partial", "rename"):
            assert (mode, None, 2) in http.pages, http.pages
        assert any(
            mode == "move" and since is not None and since > saved_since
            for mode, since, _ in http.pages
        )
    check_journal(data, receipts, denial, len(modes))
    if denial:
        print("PASS writeBack declared, board read allowed, close forbidden before dispatch")
    print(
        "PASS", scope, "poll, restart, access, rate limit, partial page, rollback, move and reuse"
    )


def check_journal(data, receipts, denial, attempts):
    audit = {}
    closes = {}
    for file in data.rglob("*"):
        if file.is_file():
            raw = file.read_bytes()
            assert SECRET.encode() not in raw and SECRET.encode().hex().encode() not in raw
            if file.parent.name == "provider-probe-audit" and file.suffix == ".json":
                entry = json.loads(raw)
                phase = entry["phase"]
                if isinstance(phase, dict) and "Sync" in phase:
                    audit.setdefault(entry["operation"], []).append(phase["Sync"])
                if isinstance(phase, dict) and "Close" in phase:
                    closes.setdefault(entry["operation"], []).append(phase["Close"])
    assert len(closes) == int(denial)
    if denial:
        assert sorted(next(iter(closes.values()))) == ["Denied", "Started"]
    assert len(audit) == attempts
    for op, phases in audit.items():
        assert sorted(phases) == sorted(
            ["Started", "Committed" if op in receipts else "Unconfirmed"]
        )
    assert receipts <= audit.keys()


def check_snapshots(review):
    assert review["snapshotId"] and review["revisionCount"] == 2
    first, latest = review["revisions"]
    original, other = first["files"]
    (updated,) = latest["files"]
    for file in (original, other, updated):
        assert file["uploaded"] is True and file["path"] == "one.txt"
    assert original["originNumber"] == updated["originNumber"] != other["originNumber"]
    assert original["patch"] == "@@ -1 +1 @@\n-old\n+new\n"
    assert other["patch"] == "@@ -1 +1 @@\n-blue\n+green\n"
    assert updated["patch"] == "@@ -1 +1 @@\n-new\n+final\n"
    assert other["discussions"] == updated["discussions"] == []
    assert original["discussions"] == [
        dict(side="after", line=1, resolved=False, comments=["Keep **new** in `one.txt`."]),
        dict(side="after", line=1, resolved=True, comments=["See _original_ snapshot."]),
    ]


def review_profile(root, binaries, fixture, scope):
    scope, program, opts, port = prepare(root, binaries, None, fixture, scope)
    (root / "scenario").write_text("links-snapshots")
    check_wire(program, scope)
    with gateway(binaries / "nessa", opts, port) as (_, call):
        source = dict(kind="provider", providerId="contract")
        call("issue.setSource", dict(**PROJECT, source=source, sourceVersion=0))
        status = call("issue.sync", BOARD)["status"]
        assert status["lastOutcome"] == "complete"

        def cards(**extra):
            board = call("issue.list", dict(**BOARD, **extra))["providerBoard"]
            assert not board["more"] and len(board["issues"]) == 2
            result = {card["issueId"]: card for card in board["issues"]}
            assert len(result) == 2 and all(result)
            assert all("closeToken" not in card for card in result.values())
            return result

        plain = cards()
        assert all("reviews" not in card for card in plain.values())
        linked = []
        for issue in plain:
            opened = cards(providerReviewsFor=issue)
            (review,) = opened[issue].pop("reviews")
            assert opened == plain
            check_snapshots(review)
            linked.append(review)
        assert linked[0] == linked[1]
        after = cards()
        assert after == plain
    print("PASS two issues share one review, ordered uploads and revision-specific Markdown")


def socket_tests(selector):
    result = subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "nessa-gateway",
            "--lib",
            "--",
            f"subscriptions::provider_probe::binding::{selector}",
        ],
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    print(result.stdout)
    return result.stdout


def conditional_writes():
    output = socket_tests("close::")
    for name in ("close_version", "close_denied", "close_receipt"):
        assert f"::spec_provider_018_{name} ... ok" in output
    print("PASS built-in fake only: applied, competing edit preserved, receipt without redispatch")


def main():
    parser = argparse.ArgumentParser(description="Run trusted synthetic provider fixtures only")
    parser.add_argument("binaries", type=Path, help="directory containing the built nessa binary")
    parser.add_argument("--fixture", type=Path, help="standalone polling scenario executable")
    parser.add_argument("--scope", help="fixture scope (default synthetic-team-42)")
    parser.add_argument("--check-write-denial", action="store_true", help="require close-ok mode")
    parser.add_argument(
        "--check-reviews", action="store_true", help="require links-snapshots and Cargo"
    )
    parser.add_argument(
        "--check-conditional-write",
        action="store_true",
        help="built-in board.py only, requires Cargo and the default synthetic scope",
    )
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable Python assertions")
    if not args.fixture and (
        args.scope is not None or args.check_write_denial or args.check_reviews
    ):
        parser.error("fixture options require --fixture")
    binaries = args.binaries.resolve()
    scope = SCOPE if args.scope is None else args.scope
    if args.check_conditional_write:
        if not args.fixture or args.fixture.resolve() != FIXTURE or scope != SCOPE:
            parser.error(
                "--check-conditional-write requires the built-in board.py and default scope"
            )
        args.fixture = FIXTURE
    if args.check_reviews:
        with tempfile.TemporaryDirectory() as tmp:
            review_profile(Path(tmp), binaries, args.fixture, scope)
        denial = "board_access_does_not_grant_provider_reviews"
        output = socket_tests(denial)
        assert f"::{denial} ... ok" in output
        print("PASS built-in Cedar denial preserves issue reads")
    with tempfile.TemporaryDirectory() as tmp:
        if args.fixture:
            poll(
                Path(tmp),
                binaries,
                None,
                fixture=args.fixture,
                scope=scope,
                denial=args.check_write_denial or args.check_conditional_write,
            )
            if args.check_conditional_write:
                conditional_writes()
            return
        poll(Path(tmp), binaries, None, denial=True)
    with (
        ThreadingHTTPServer(("127.0.0.1", 0), Github) as http,
        tempfile.TemporaryDirectory() as tmp,
    ):
        threading.Thread(target=http.serve_forever, daemon=True).start()
        try:
            poll(Path(tmp), binaries, http)
        finally:
            http.shutdown()
    print(
        "PASS GitHub read-only, unsupported mutate/receipt/append and GET-only HTTP. Checking conditional close on the write-capable fake only."
    )
    conditional_writes()


if __name__ == "__main__":
    main()
