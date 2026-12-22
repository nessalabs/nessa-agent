import assert from "node:assert/strict"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, dirname, join } from "node:path"
import test from "node:test"

import {
  LINUX_RUNTIME_TARGET,
  prepareLinuxRuntime,
  verifyLinuxRuntimeExecutables,
} from "./prepare-linux.mjs"
import { verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"

const GHOSTTY_ENV = { PTY_RUNTIME_GHOSTTY_SOURCE: "/ghostty" }

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "nessa-prepare-linux-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  for (const [name, contents] of [
    ["target/release/nessa", "gateway"],
    ["target/release/nessa-mcp", "mcp"],
    ["target/release/nessa-terminal-helper", "helper"],
    ["dist/desktop.html", "<!doctype html>"],
    ["dist/assets/desktop.js", "window"],
  ]) {
    const file = join(root, name)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, contents, { mode: 0o755 })
  }
  for (const [name, dependency, version] of [
    ["claude-acp", "@agentclientprotocol/claude-agent-acp", "0.76.0"],
    ["codex-acp", "@agentclientprotocol/codex-acp", "1.12.0"],
  ]) {
    const harness = join(root, "crates/nessa-sdk/harnesses", name)
    mkdirSync(harness, { recursive: true })
    writeFileSync(
      join(harness, "package.json"),
      JSON.stringify({ private: true, dependencies: { [dependency]: version } }),
    )
    writeFileSync(join(harness, "package-lock.json"), "{}")
  }
  return root
}

function commands(root, calls) {
  return (command, args, options = {}) => {
    calls.push({ args, command, options })
    if (command === "rustc") return `rustc 1.90.0\nhost: ${LINUX_RUNTIME_TARGET}\n`
    if (command === "cargo" && args[0] === "metadata")
      return JSON.stringify({ target_directory: join(root, "target") })
    if (command === "npm") {
      const bin = join(options.cwd, "node_modules/.bin")
      const packageDirectory = join(options.cwd, "node_modules/package")
      mkdirSync(bin, { recursive: true })
      mkdirSync(packageDirectory, { recursive: true })
      writeFileSync(join(packageDirectory, "index.js"), "entry", { mode: 0o755 })
      symlinkSync("../package/index.js", join(bin, "agent"))
    }
  }
}

function successfulProbe(calls) {
  return (command, args, options) => {
    calls.push({ args, command, options })
    if (basename(command) === "node")
      return { status: 0, stdout: "v26.8.1\n", stderr: "" }
    if (basename(command) === "nessa") return { status: 0, stdout: "Nessa\n", stderr: "" }
    if (basename(command) === "nessa-terminal-helper")
      return { status: 2, stdout: "", stderr: "" }
    return {
      status: 1,
      stdout: "",
      stderr: "expected --workspace PATH --audit-directory PATH",
    }
  }
}

test("Linux assembly publishes and freshly verifies the complete runtime", (t) => {
  const root = fixture(t)
  const commandCalls = []
  const probeCalls = []
  const manifest = prepareLinuxRuntime({
    environment: GHOSTTY_ENV,
    arch: "x64",
    platform: "linux",
    requestedTarget: LINUX_RUNTIME_TARGET,
    root,
    run: commands(root, commandCalls),
    probe: successfulProbe(probeCalls),
    prepareNode({ executable, out }) {
      writeFileSync(join(out, executable), "node", { mode: 0o755 })
      writeFileSync(join(out, "NODE-LICENSE"), "license")
      return "26.8.1"
    },
  })
  const out = join(root, "src-tauri/runtime")
  assert.equal(manifest.target, LINUX_RUNTIME_TARGET)
  assert.equal(manifest.node, "26.8.1")
  assert.deepEqual(manifest.executables, [
    "node",
    "nessa",
    "nessa-mcp",
    "nessa-terminal-helper",
  ])
  assert.equal(verifyRuntimeFingerprint(out), manifest.fingerprint)
  for (const path of [
    "node",
    "nessa",
    "nessa-mcp",
    "nessa-terminal-helper",
    "claude-acp/node_modules/.bin/agent",
    "codex-acp/node_modules/.bin/agent",
    "NODE-LICENSE",
    "manifest.json",
    "web/desktop.html",
    "web/assets/desktop.js",
  ])
    assert.equal(typeof readFileSync(join(out, path), "utf8"), "string")
  assert.deepEqual(
    probeCalls.map(({ args, command, options }) => [
      basename(command),
      args,
      options.timeout,
    ]),
    [
      ["node", ["--version"], 5_000],
      ["nessa", ["--help"], 5_000],
      ["nessa-mcp", ["--help"], 5_000],
      ["nessa-terminal-helper", [], 5_000],
    ],
  )
})

test("the runtime is a release build unless a debug one is asked for by name", (t) => {
  const built = (profile) => {
    const root = fixture(t)
    if (profile === "dev")
      renameSync(join(root, "target/release"), join(root, "target/debug"))
    const calls = []
    prepareLinuxRuntime({
      environment: {
        ...GHOSTTY_ENV,
        ...(profile === undefined ? {} : { NESSA_RUNTIME_PROFILE: profile }),
      },
      arch: "x64",
      platform: "linux",
      root,
      run: commands(root, calls),
      probe: successfulProbe([]),
      prepareNode({ executable, out }) {
        writeFileSync(join(out, executable), "node", { mode: 0o755 })
        writeFileSync(join(out, "NODE-LICENSE"), "license")
        return "26.8.1"
      },
    })
    return calls
      .filter(({ command, args }) => command === "cargo" && args[0] === "build")
      .map(({ args }) => args.includes("--release"))
  }
  assert.deepEqual(built(undefined), [true, true])
  assert.deepEqual(built("release"), [true, true])
  assert.deepEqual(built("dev"), [false, false])
  assert.throws(() => built("debug"), /takes release or dev, not debug/)
})

test("Linux platform, architecture, and requested target refuse before effects", () => {
  for (const options of [
    { platform: "darwin", arch: "x64", requestedTarget: LINUX_RUNTIME_TARGET },
    { platform: "linux", arch: "arm64", requestedTarget: LINUX_RUNTIME_TARGET },
    { platform: "linux", arch: "x64", requestedTarget: "aarch64-unknown-linux-gnu" },
    { platform: "linux", arch: "ia32" },
  ]) {
    let effects = 0
    assert.throws(() =>
      prepareLinuxRuntime({
        environment: GHOSTTY_ENV,
        ...options,
        run() {
          effects += 1
        },
        prepareNode() {
          effects += 1
        },
      }),
    )
    assert.equal(effects, 0)
  }
})

test("Linux requires the native Rust target before build or output mutation", (t) => {
  const root = fixture(t)
  const out = join(root, "src-tauri/runtime")
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "manifest.json"), "previous")
  const calls = []
  assert.throws(
    () =>
      prepareLinuxRuntime({
        environment: GHOSTTY_ENV,
        arch: "x64",
        platform: "linux",
        root,
        run(command) {
          calls.push(command)
          return "rustc 1.90.0\nhost: aarch64-unknown-linux-gnu\n"
        },
      }),
    /native Rust target/,
  )
  assert.deepEqual(calls, ["rustc"])
  assert.equal(readFileSync(join(out, "manifest.json"), "utf8"), "previous")
})

test("Linux executable validation rejects wrong Node, unfinished probes, and unbuilt terminal helper", () => {
  const executables = Object.values(runtimeExecutables("linux"))
  assert.throws(
    () =>
      verifyLinuxRuntimeExecutables({
        executables,
        out: "/runtime",
        probe: () => ({ status: 0, stdout: "v26.8.0\n", stderr: "" }),
      }),
    /did not report v26.8.1/,
  )
  assert.throws(
    () =>
      verifyLinuxRuntimeExecutables({
        executables,
        out: "/runtime",
        probe: () => ({ status: null, signal: "SIGTERM", stdout: "", stderr: "" }),
      }),
    /did not finish its bounded probe/,
  )
  assert.throws(
    () =>
      verifyLinuxRuntimeExecutables({
        executables,
        out: "/runtime",
        probe(command) {
          if (basename(command) === "node")
            return { status: 0, stdout: "v26.8.1\n", stderr: "" }
          if (basename(command) === "nessa")
            return { status: 0, stdout: "Nessa\n", stderr: "" }
          if (basename(command) === "nessa-mcp")
            return { status: 1, stdout: "", stderr: "expected --workspace PATH" }
          return {
            status: 1,
            stdout: "",
            stderr: "nessa-terminal-helper requires its engine feature",
          }
        },
      }),
    /runtime\/nessa-terminal-helper did not answer its engine probe/,
  )
})
