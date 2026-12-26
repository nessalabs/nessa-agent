import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

const bootstrap = fileURLToPath(
  new URL("../../docs/guides/headless-gateway/nessa-gateway-bootstrap", import.meta.url),
)

/** A box directory and a bin directory of stand-ins, removed after `t`. */
function sandbox(t) {
  const root = mkdtempSync(join(tmpdir(), "nessa-box-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const bin = join(root, "bin")
  mkdirSync(bin)
  // The helper runs ~/.nessa-box/runtime/nessa and ~/.nessa-box/bin/cloudflared.
  const box = join(root, "box")
  mkdirSync(box)
  symlinkSync(bin, join(box, "runtime"))
  symlinkSync(bin, join(box, "bin"))
  const program = (name, body) =>
    writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 })
  const run = (command, env = {}) =>
    spawnSync("bash", [bootstrap, ...[command].flat()], {
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: bin + ":" + process.env.PATH,
        HOME: root,
        NESSA_BOX_DIR: box,
        NESSA_BOOTSTRAP_WAIT_SECONDS: "2",
        ...env,
      },
    })
  return { root, bin, box, program, run }
}

test("a gateway that is not answering is drained only when no process of it runs", (t) => {
  const { box, program, run } = sandbox(t)
  program("curl", "exit 1")
  assert.deepEqual(JSON.parse(run("drain").stdout), { drained: true }, "never started")

  mkdirSync(box, { recursive: true })
  const sleeper = spawnSync("sh", ["-c", "sleep 30 >/dev/null 2>&1 & echo $!"], {
    encoding: "utf8",
  })
  const pid = sleeper.stdout.trim()
  t.after(() => {
    try {
      process.kill(Number(pid))
    } catch {
      // Already ended.
    }
  })
  writeFileSync(join(box, "gateway.pid"), pid + "\n")
  assert.deepEqual(
    JSON.parse(run("drain").stdout),
    { drained: false },
    "started, not answering",
  )

  writeFileSync(join(box, "gateway.pid"), "not-a-pid\n")
  assert.deepEqual(JSON.parse(run("drain").stdout), { drained: true }, "unreadable pid")
})

test("a healthy gateway is drained only when gateway.drain says plainly that it is", (t) => {
  const { program, run } = sandbox(t)
  program("curl", "exit 0")
  program(
    "nessa",
    `[ "$1 $2" = "call gateway.drain" ] || exit 9
[ -n "$FAIL" ] && exit 1
echo "$ANSWER"`,
  )
  const idle = {
    busy: false,
    runningConversations: 0,
    backgroundCommands: 0,
    appCalls: 0,
    openTerminals: 0,
  }
  for (const [answer, drained, fail = ""] of [
    [{ drained: true, activity: idle }, true],
    [
      { drained: false, activity: { ...idle, busy: true, runningConversations: 1 } },
      false,
    ],
    [{ drained: false, activity: { ...idle, busy: true, openTerminals: 2 } }, false],
    [{ drained: "true" }, false],
    [{}, false],
    ["not json", false],
    [{ drained: true }, false, "1"],
  ]) {
    const result = run("drain", { ANSWER: JSON.stringify(answer), FAIL: fail })
    assert.equal(result.status, 0, result.stderr)
    assert.deepEqual(
      JSON.parse(result.stdout),
      { drained },
      JSON.stringify([answer, fail]),
    )
  }
})

test("reopen asks a healthy gateway to admit work again, and has nothing to do otherwise", (t) => {
  const { root, program, run } = sandbox(t)
  program(
    "nessa",
    `[ "$1 $2" = "call gateway.reopen" ] || exit 9
touch "${root}/reopened"
echo '{}'`,
  )
  program("curl", "exit 1")
  let result = run("reopen")
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout), { reopened: true })
  assert.throws(() => statSync(join(root, "reopened")))
  program("curl", "exit 0")
  result = run("reopen")
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout), { reopened: true })
  assert.ok(statSync(join(root, "reopened")).isFile())
})

test("a call is the owner's, and one as the window is the desktop surface's", (t) => {
  const { box, program, run } = sandbox(t)
  program("curl", "exit 0")
  program("nessa", `printf '{"asked":"%s"}\\n' "$*"`)
  const surfaces = join(box, "gateway", "auth", "surfaces")
  for (const [command, token] of [
    ["call", "nessa-cli.token"],
    ["call-as-window", "nessa-panel.token"],
  ]) {
    const result = run([command, "sessions.get"])
    assert.equal(result.status, 0, result.stderr)
    assert.equal(
      JSON.parse(result.stdout).asked,
      `call sessions.get --params - --credential-file ${join(surfaces, token)}`,
    )
  }
})

test("create starts both processes and prints the app tunnel and the desktop credential", (t) => {
  const { root, box, program, run } = sandbox(t)
  const data = join(box, "gateway")
  // The stand-in server provisions its desktop surface credential on start,
  // as `nessa server --provision-local` does, and records how it was started.
  program(
    "nessa",
    `if [ "$1 $2" = "call gateway.reopen" ]; then
  [ "$5" = --credential-file ] && [ "$6" = "$NESSA_DATA_DIR/auth/surfaces/nessa-cli.token" ] && [ -s "$6" ] || exit 22
  touch "${root}/reopened"
  exit 0
fi
[ "$1" = server ] || exit 9
mkdir -p "$NESSA_DATA_DIR/auth/surfaces"
printf 'owner-secret\\n' > "$NESSA_DATA_DIR/auth/surfaces/nessa-cli.token"
printf 'desktop-secret\\n' > "$NESSA_DATA_DIR/auth/surfaces/nessa-panel.token"
printf '%s\\n' "$*" > "${root}/server-args"
touch "${root}/healthy"
sleep 5`,
  )
  program("cloudflared", `printf '%s\\n' "$*" > "${root}/tunnel-args"\nsleep 5`)
  program(
    "curl",
    `case "$*" in
  *"/health"*"127.0.0.1"*|*"127.0.0.1"*"/health"*) [ -e "${root}/healthy" ] ;;
  *"/quicktunnel"*) echo '{"hostname":"box-1.trycloudflare.com"}' ;;
  *"https://box-1.trycloudflare.com/health"*) exit 0 ;;
  *) exit 1 ;;
esac`,
  )
  const result = run("create")
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout), {
    url: "wss://box-1.trycloudflare.com",
    credential: "desktop-secret",
  })
  assert.match(
    readFileSync(join(root, "server-args"), "utf8"),
    new RegExp(
      `server --provision-local --vault-passphrase-file ${join(box, "vault-passphrase")}`,
    ),
  )
  assert.match(
    readFileSync(join(root, "tunnel-args"), "utf8"),
    /tunnel --no-autoupdate --metrics 127\.0\.0\.1:20241 --url http:\/\/127\.0\.0\.1:7420/,
  )
  assert.equal(statSync(join(box, "vault-passphrase")).mode & 0o777, 0o600)
  assert.ok(readFileSync(join(box, "vault-passphrase"), "utf8").trim().length >= 40)
  assert.ok(statSync(data).isDirectory())

  const status = run("status")
  assert.equal(status.status, 0, status.stderr)
  assert.deepEqual(JSON.parse(status.stdout), { url: "wss://box-1.trycloudflare.com" })
  // A running gateway may be one a sleep drained and left running.
  assert.ok(statSync(join(root, "reopened")).isFile())
})

test("create fails, printing nothing, when the tunnel never serves the gateway", (t) => {
  const { root, program, run } = sandbox(t)
  program("nessa", `touch "${root}/healthy"\nsleep 5`)
  program("cloudflared", "sleep 5")
  program(
    "curl",
    `case "$*" in
  *"127.0.0.1:7420/health"*) [ -e "${root}/healthy" ] ;;
  *) exit 1 ;;
esac`,
  )
  const result = run("create")
  assert.notEqual(result.status, 0)
  assert.equal(result.stdout, "")
  assert.match(result.stderr, /app tunnel did not serve this gateway/)
})

test("the helper refuses an unknown command", () => {
  assert.throws(() => execFileSync("bash", [bootstrap, "nap"], { stdio: "pipe" }))
})
