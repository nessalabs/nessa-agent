import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import {
  GHOSTTY_PREPARE_COMMAND,
  buildDevGateway,
  formatGhosttyNotice,
  resolvePreparedGhostty,
  runDevGateway,
} from "./dev-server.mjs"

const REV = "a".repeat(40)
const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..")

function checkoutFixture(t) {
  const root = mkdtempSync(join(tmpdir(), "nessa-dev-server-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  mkdirSync(join(root, "crates/nessa-gateway-desk"), { recursive: true })
  mkdirSync(join(root, "scripts/terminal"), { recursive: true })
  copyFileSync(
    join(repoRoot, "scripts/terminal/ghostty.sh"),
    join(root, "scripts/terminal/ghostty.sh"),
  )
  writeFileSync(
    join(root, "crates/nessa-gateway-desk/Cargo.toml"),
    `pty-runtime = { git = "https://github.com/nessalabs/pty-runtime", rev = "${REV}", optional = true }\n`,
  )
  return root
}

test("ghostty.sh reads the pin from this checkout", () => {
  const pin = execFileSync(join(repoRoot, "scripts/terminal/ghostty.sh"), ["--pin"], {
    encoding: "utf8",
  })
  assert.match(pin, /^[0-9a-f]{40}\n$/)
})

function writeGhosttyLibrary(source) {
  const lib = join(source, "zig-out/lib")
  mkdirSync(lib, { recursive: true })
  writeFileSync(join(lib, "libghostty-vt.a"), "archive")
}

test("dev-server delegates Ghostty discovery to ghostty.sh rather than re-owning pin or cache layout", () => {
  const source = readFileSync(join(repoRoot, "scripts/dev-server.mjs"), "utf8")
  assert.doesNotMatch(source, /libghostty-vt\.a/)
  assert.doesNotMatch(source, /\.vendor\/pty-runtime/)
  assert.doesNotMatch(source, /Cargo\.toml/)
  const pkg = JSON.parse(readFileSync(join(repoRoot, "package.json"), "utf8"))
  assert.equal(
    pkg.scripts["server:run"],
    "node scripts/dev-agent-config.mjs && node scripts/dev-server.mjs",
  )
})

test(
  "resolves prepared Ghostty through ghostty.sh --check from env or pinned vendor cache and reports when absent",
  { skip: process.platform === "win32" },
  (t) => {
    const root = checkoutFixture(t)
    const baseEnv = { PATH: process.env.PATH }

    const missing = resolvePreparedGhostty(root, baseEnv, "darwin")
    assert.equal(missing.status, "missing")
    assert.match(formatGhosttyNotice(missing), new RegExp(GHOSTTY_PREPARE_COMMAND))

    const envSource = join(root, "custom-ghostty")
    mkdirSync(envSource, { recursive: true })
    const badEnv = resolvePreparedGhostty(
      root,
      { ...baseEnv, PTY_RUNTIME_GHOSTTY_SOURCE: envSource },
      "darwin",
    )
    assert.equal(badEnv.status, "missing")
    assert.match(badEnv.reason, /libghostty-vt\.a/)

    writeGhosttyLibrary(envSource)
    assert.deepEqual(
      resolvePreparedGhostty(
        root,
        { ...baseEnv, PTY_RUNTIME_GHOSTTY_SOURCE: envSource },
        "darwin",
      ),
      { status: "ready", source: envSource },
    )

    const cachedSource = join(
      root,
      ".vendor/pty-runtime",
      REV,
      "work/experiment-cache/ghostty-1234",
    )
    writeGhosttyLibrary(cachedSource)
    assert.deepEqual(resolvePreparedGhostty(root, baseEnv, "linux"), {
      status: "ready",
      source: cachedSource,
    })

    assert.deepEqual(resolvePreparedGhostty(root, baseEnv, "win32"), {
      status: "unsupported",
    })
  },
)

test(
  "buildDevGateway builds helper and terminals feature when Ghostty is prepared",
  { skip: process.platform === "win32" },
  (t) => {
    const root = checkoutFixture(t)
    const cachedSource = join(
      root,
      ".vendor/pty-runtime",
      REV,
      "work/experiment-cache/ghostty-1234",
    )
    writeGhosttyLibrary(cachedSource)

    const calls = []
    const notices = []
    const outcome = buildDevGateway({
      root,
      environment: { PATH: process.env.PATH },
      platform: "darwin",
      run(command, args, options) {
        calls.push({ command, args, env: options.env })
      },
      report(line) {
        notices.push(line)
      },
    })

    assert.equal(outcome.terminals, true)
    assert.deepEqual(
      calls.map(({ command, args }) => [command, ...args]),
      [
        ["cargo", "build", "-p", "nessa-terminal-helper", "--features", "engine"],
        ["cargo", "build", "-p", "nessa-server", "--features", "nessa-server/terminals"],
      ],
    )
    assert.equal(calls[0].env.PTY_RUNTIME_GHOSTTY_SOURCE, cachedSource)
    assert.ok(!notices.some((line) => line.includes("terminals disabled")))
  },
)

test(
  "buildDevGateway reports preparation instructions when Ghostty is absent",
  { skip: process.platform === "win32" },
  (t) => {
    const root = checkoutFixture(t)
    const calls = []
    const notices = []
    const outcome = buildDevGateway({
      root,
      environment: { PATH: process.env.PATH },
      platform: "darwin",
      run(command, args) {
        calls.push([command, ...args])
      },
      report(line) {
        notices.push(line)
      },
    })

    assert.equal(outcome.terminals, false)
    assert.deepEqual(calls, [["cargo", "build", "-p", "nessa-server"]])
    assert.match(notices.join("\n"), /terminals disabled/)
    assert.match(notices.join("\n"), /scripts\/terminal\/ghostty\.sh/)
  },
)

test(
  "runDevGateway builds helper and launches server with terminals once Ghostty is prepared",
  { skip: process.platform === "win32" },
  (t) => {
    const root = checkoutFixture(t)
    const cachedSource = join(
      root,
      ".vendor/pty-runtime",
      REV,
      "work/experiment-cache/ghostty-1234",
    )
    writeGhosttyLibrary(cachedSource)

    const builds = []
    const spawns = []
    const notices = []
    const status = runDevGateway({
      root,
      args: ["--port", "7421"],
      environment: { PATH: process.env.PATH },
      platform: "linux",
      run(command, args, options) {
        builds.push({ command, args, env: options.env })
      },
      spawn(command, args) {
        spawns.push([command, ...args])
        return { status: 0 }
      },
      report(line) {
        notices.push(line)
      },
    })

    assert.equal(status, 0)
    assert.deepEqual(
      builds.map(({ command, args }) => [command, ...args]),
      [["cargo", "build", "-p", "nessa-terminal-helper", "--features", "engine"]],
    )
    assert.equal(builds[0].env.PTY_RUNTIME_GHOSTTY_SOURCE, cachedSource)
    assert.deepEqual(spawns, [
      [
        "cargo",
        "run",
        "-p",
        "nessa-server",
        "--features",
        "nessa-server/terminals",
        "--",
        "server",
        "--provision-local",
        "--port",
        "7421",
      ],
    ])
    assert.deepEqual(notices, [])
  },
)

test(
  "runDevGateway explains how to prepare Ghostty before starting without terminals",
  { skip: process.platform === "win32" },
  (t) => {
    const root = checkoutFixture(t)
    const builds = []
    const spawns = []
    const notices = []
    const status = runDevGateway({
      root,
      environment: { PATH: process.env.PATH },
      platform: "darwin",
      run(command, args) {
        builds.push([command, ...args])
      },
      spawn(command, args) {
        spawns.push([command, ...args])
        return { status: 0 }
      },
      report(line) {
        notices.push(line)
      },
    })

    assert.equal(status, 0)
    assert.deepEqual(builds, [])
    assert.deepEqual(spawns, [
      ["cargo", "run", "-p", "nessa-server", "--", "server", "--provision-local"],
    ])
    assert.match(notices.join("\n"), /terminals disabled/)
    assert.match(notices.join("\n"), /scripts\/terminal\/ghostty\.sh/)
  },
)
