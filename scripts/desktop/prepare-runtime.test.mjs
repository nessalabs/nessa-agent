import assert from "node:assert/strict"
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { brotliDecompressSync } from "node:zlib"

import { assembleDesktopRuntime, rustHostTarget } from "./prepare-runtime.mjs"
import { runtimeFingerprint, verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"

const GHOSTTY_ENV = { PTY_RUNTIME_GHOSTTY_SOURCE: "/ghostty" }

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "nessa-prepare-runtime-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const target = join(root, "target")
  const out = join(root, "src-tauri/runtime")
  for (const [name, contents] of [
    ["target/release/nessa", "gateway"],
    ["target/release/nessa-mcp", "mcp"],
    ["target/release/nessa-terminal-helper", "helper"],
    ["dist/desktop.html", "<!doctype html>"],
    ["dist/assets/desktop-abc.js", "run()"],
    ["dist/assets/desktop-abc.css", ".row { color: inherit }\n".repeat(100)],
    ["dist/index.html", "panel"],
    ["dist/output.html", "output"],
    ["dist/nessa-stage.json", "{}"],
  ]) {
    const file = join(root, name)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, contents, {
      mode: name.startsWith("target/release/") ? 0o755 : 0o644,
    })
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
  return { out, root, target }
}

function fakeCommands(target, calls) {
  return (command, args, options = {}) => {
    calls.push({ args, command, options })
    if (command === "rustc") return "rustc 1.90.0\nhost: aarch64-apple-darwin\n"
    if (command === "cargo" && args[0] === "metadata")
      return JSON.stringify({ target_directory: target })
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

test("the Rust host target must be present and exact", () => {
  assert.equal(
    rustHostTarget("rustc 1.90.0\nbinary: rustc\nhost: x86_64-unknown-linux-gnu\n"),
    "x86_64-unknown-linux-gnu",
  )
  assert.throws(() => rustHostTarget("rustc 1.90.0\n"), /did not report its host target/)
})

test("assembly publishes one complete relocatable runtime manifest", (t) => {
  const { out, root, target } = fixture(t)
  const calls = []
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "removed-resource"), "stale")
  const node = join(root, "downloaded-node")
  const license = join(root, "downloaded-node-license")
  writeFileSync(node, "node")
  writeFileSync(license, "license")

  const manifest = assembleDesktopRuntime({
    environment: GHOSTTY_ENV,
    root,
    out,
    executables: runtimeExecutables("darwin"),
    requestedTarget: "aarch64-apple-darwin",
    run: fakeCommands(target, calls),
    prepareNode({ executable, out: runtime }) {
      cpSync(node, join(runtime, executable))
      chmodSync(join(runtime, executable), 0o755)
      cpSync(license, join(runtime, "NODE-LICENSE"))
      return "26.8.1"
    },
    finalizeExecutables({ executables, out: runtime }) {
      assert.deepEqual(executables, [
        "node",
        "nessa",
        "nessa-mcp",
        "nessa-terminal-helper",
      ])
      for (const name of executables)
        assert.equal(typeof readFileSync(join(runtime, name), "utf8"), "string")
      writeFileSync(join(runtime, "nessa"), "signed gateway")
      assert.equal(existsSync(join(runtime, "models.json")), false)
    },
  })

  for (const call of calls.filter(({ command }) => command === "npm")) {
    assert.ok(call.args.includes("--omit=optional"))
    assert.ok(call.args.includes("--ignore-scripts"))
  }
  const envCalls = calls.filter(
    ({ args, command }) =>
      (command === "cargo" && args[0] === "build") ||
      command === "scripts/terminal/assert-server-omits-ghostty.sh",
  )
  assert.equal(envCalls.length, 3)
  for (const call of envCalls) {
    assert.equal(
      call.options.env?.PTY_RUNTIME_GHOSTTY_SOURCE,
      GHOSTTY_ENV.PTY_RUNTIME_GHOSTTY_SOURCE,
    )
  }
  assert.deepEqual(manifest, {
    node: "26.8.1",
    claudeAcp: "0.76.0",
    codexAcp: "1.12.0",
    target: "aarch64-apple-darwin",
    executables: ["node", "nessa", "nessa-mcp", "nessa-terminal-helper"],
    fingerprint: runtimeFingerprint(out),
  })
  assert.deepEqual(JSON.parse(readFileSync(join(out, "manifest.json"), "utf8")), manifest)
  assert.equal(readFileSync(join(out, "nessa"), "utf8"), "signed gateway")
  assert.equal(readFileSync(join(out, "nessa-terminal-helper"), "utf8"), "helper")
  assert.equal(manifest.fingerprint, runtimeFingerprint(out))
  assert.equal(verifyRuntimeFingerprint(out), manifest.fingerprint)
  assert.throws(() => readFileSync(join(out, "removed-resource")), /ENOENT/)
  assert.equal(readFileSync(join(out, "web/desktop.html"), "utf8"), "<!doctype html>")
  assert.equal(readFileSync(join(out, "web/assets/desktop-abc.js"), "utf8"), "run()")
  assert.deepEqual(
    brotliDecompressSync(readFileSync(join(out, "web/assets/desktop-abc.css.br"))),
    readFileSync(join(root, "dist/assets/desktop-abc.css")),
  )
  assert.throws(
    () => readFileSync(join(root, "dist/assets/desktop-abc.css.br")),
    /ENOENT/,
  )
  assert.equal(readFileSync(join(out, "web/output.html"), "utf8"), "output")
  assert.equal(readFileSync(join(out, "web/index.html"), "utf8"), "panel")
  assert.throws(() => readFileSync(join(out, "web/nessa-stage.json")), /ENOENT/)
  assert.equal(
    readFileSync(join(out, "claude-acp/node_modules/.bin/agent"), "utf8"),
    "entry",
  )
  assert.equal(
    readFileSync(join(out, "codex-acp/node_modules/.bin/agent"), "utf8"),
    "entry",
  )
  assert.deepEqual(
    calls.map(({ args, command }) => [command, args[0]]),
    [
      ["rustc", "-vV"],
      ["cargo", "build"],
      ["scripts/terminal/assert-server-omits-ghostty.sh", undefined],
      ["cargo", "build"],
      ["cargo", "metadata"],
      ["npm", "ci"],
      ["npm", "ci"],
    ],
  )
  assert.deepEqual(calls[1].args, [
    "build",
    "--release",
    "-p",
    "nessa-terminal-helper",
    "--features",
    "engine",
  ])
  assert.deepEqual(calls[3].args, [
    "build",
    "--release",
    "-p",
    "nessa-server",
    "--features",
    "nessa-server/terminals",
    "-p",
    "nessa-mcp",
  ])
})

test("a POSIX runtime is refused when PTY_RUNTIME_GHOSTTY_SOURCE is unset or blank", (t) => {
  const { out, root, target } = fixture(t)
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "manifest.json"), '{"fingerprint":"previous"}')

  for (const environment of [{}, { PTY_RUNTIME_GHOSTTY_SOURCE: "   " }]) {
    const calls = []
    assert.throws(
      () =>
        assembleDesktopRuntime({
          environment,
          root,
          out,
          executables: runtimeExecutables("darwin"),
          requestedTarget: "aarch64-apple-darwin",
          run: fakeCommands(target, calls),
          prepareNode() {
            assert.fail("Node preparation ran without Ghostty source")
          },
          finalizeExecutables() {
            assert.fail("finalization ran without Ghostty source")
          },
        }),
      /PTY_RUNTIME_GHOSTTY_SOURCE.*scripts\/terminal\/ghostty\.sh/,
    )
    assert.deepEqual(
      calls.map(({ command }) => command),
      ["rustc"],
    )
    assert.equal(
      readFileSync(join(out, "manifest.json"), "utf8"),
      '{"fingerprint":"previous"}',
    )
  }
})

test("a runtime is not assembled before the window it serves is built", (t) => {
  const { out, root, target } = fixture(t)
  rmSync(join(root, "dist"), { recursive: true, force: true })
  const calls = []
  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        requestedTarget: "aarch64-apple-darwin",
        run: fakeCommands(target, calls),
        prepareNode() {
          assert.fail("Node preparation ran without a built window")
        },
        finalizeExecutables() {
          assert.fail("finalization ran without a built window")
        },
      }),
    /pnpm build/,
  )
  assert.deepEqual(
    calls.map(({ command }) => command),
    ["rustc"],
  )
})

test("a mismatched target leaves the last complete runtime untouched", (t) => {
  const { out, root, target } = fixture(t)
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "manifest.json"), '{"fingerprint":"previous"}')
  const calls = []

  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        requestedTarget: "x86_64-apple-darwin",
        run: fakeCommands(target, calls),
        prepareNode() {
          assert.fail("Node preparation ran for a mismatched target")
        },
        finalizeExecutables() {
          assert.fail("finalization ran for a mismatched target")
        },
      }),
    /target architecture/,
  )
  assert.equal(
    readFileSync(join(out, "manifest.json"), "utf8"),
    '{"fingerprint":"previous"}',
  )
  assert.deepEqual(
    calls.map(({ command }) => command),
    ["rustc"],
  )
})

test("an output link is refused before build or writes through it", (t) => {
  const { out, root, target } = fixture(t)
  const external = join(root, "external-runtime")
  mkdirSync(dirname(out), { recursive: true })
  mkdirSync(external)
  writeFileSync(join(external, "manifest.json"), "external")
  symlinkSync(external, out)
  const calls = []

  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        run: fakeCommands(target, calls),
        prepareNode() {
          assert.fail("Node preparation ran through an output link")
        },
        finalizeExecutables() {
          assert.fail("finalization ran through an output link")
        },
      }),
    /owned directory/,
  )
  assert.deepEqual(
    calls.map(({ command }) => command),
    ["rustc"],
  )
  assert.equal(readFileSync(join(external, "manifest.json"), "utf8"), "external")
})

test("invalid cargo metadata leaves no stale published manifest", (t) => {
  const { out, root, target } = fixture(t)
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "manifest.json"), '{"fingerprint":"previous"}')
  const run = fakeCommands(target, [])

  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        run(command, args, options) {
          if (command === "cargo" && args[0] === "metadata") return "{}"
          return run(command, args, options)
        },
        prepareNode() {
          assert.fail("Node preparation ran with invalid cargo metadata")
        },
        finalizeExecutables() {
          assert.fail("finalization ran with invalid cargo metadata")
        },
      }),
    /did not report its target directory/,
  )
  assert.throws(() => readFileSync(join(out, "manifest.json")), /ENOENT/)
})

test("a cancelled build leaves no stale published manifest", (t) => {
  const { out, root } = fixture(t)
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "manifest.json"), '{"fingerprint":"previous"}')

  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        run(command) {
          if (command === "rustc") return "rustc 1.90.0\nhost: aarch64-apple-darwin\n"
          throw new Error("build cancelled")
        },
        prepareNode() {
          assert.fail("Node preparation ran after cancellation")
        },
        finalizeExecutables() {
          assert.fail("finalization ran after cancellation")
        },
      }),
    /build cancelled/,
  )
  assert.throws(() => readFileSync(join(out, "manifest.json")), /ENOENT/)
})

test("failed platform finalization cannot publish a runtime manifest", (t) => {
  const { out, root, target } = fixture(t)

  assert.throws(
    () =>
      assembleDesktopRuntime({
        environment: GHOSTTY_ENV,
        root,
        out,
        executables: runtimeExecutables("darwin"),
        run: fakeCommands(target, []),
        prepareNode({ executable, out: runtime }) {
          writeFileSync(join(runtime, executable), "node", { mode: 0o755 })
          writeFileSync(join(runtime, "NODE-LICENSE"), "license")
          return "26.8.1"
        },
        finalizeExecutables() {
          throw new Error("signing refused")
        },
      }),
    /signing refused/,
  )
  assert.throws(() => readFileSync(join(out, "manifest.json")), /ENOENT/)
})

test(
  "invalid finalized outputs cannot publish a runtime manifest",
  {
    skip:
      process.platform === "win32"
        ? "Windows filesystems do not expose the POSIX execute bits this regression changes"
        : false,
  },
  (t) => {
    const { out, root, target } = fixture(t)

    assert.throws(
      () =>
        assembleDesktopRuntime({
          environment: GHOSTTY_ENV,
          root,
          out,
          executables: runtimeExecutables("darwin"),
          run: fakeCommands(target, []),
          prepareNode({ executable, out: runtime }) {
            writeFileSync(join(runtime, executable), "node", { mode: 0o755 })
            writeFileSync(join(runtime, "NODE-LICENSE"), "license")
            return "26.8.1"
          },
          finalizeExecutables({ out: runtime }) {
            chmodSync(join(runtime, "nessa"), 0o644)
          },
        }),
      /not executable: nessa/,
    )
    assert.throws(() => readFileSync(join(out, "manifest.json")), /ENOENT/)
  },
)

test("a terminals build signs and validates the helper it staged", (t) => {
  const { out, root, target } = fixture(t)
  const helper = join(target, "release/nessa-terminal-helper")
  writeFileSync(helper, "helper")
  chmodSync(helper, 0o644)
  const seen = []
  const assemble = (environment) =>
    assembleDesktopRuntime({
      environment,
      root,
      out,
      executables: runtimeExecutables("darwin"),
      requestedTarget: "aarch64-apple-darwin",
      run: fakeCommands(target, []),
      prepareNode({ executable, out: runtime }) {
        writeFileSync(join(runtime, executable), "node", { mode: 0o755 })
        writeFileSync(join(runtime, "NODE-LICENSE"), "license")
        return "26.8.1"
      },
      finalizeExecutables({ executables }) {
        seen.push(executables)
      },
    })

  if (process.platform === "win32") {
    assemble(GHOSTTY_ENV)
    assert.deepEqual(seen[0], ["node", "nessa", "nessa-mcp", "nessa-terminal-helper"])
  } else {
    assert.throws(() => assemble(GHOSTTY_ENV), /not executable: nessa-terminal-helper/)
    chmodSync(helper, 0o755)
    assemble(GHOSTTY_ENV)
    assert.deepEqual(seen.at(-1), ["node", "nessa", "nessa-mcp", "nessa-terminal-helper"])
  }
  assert.equal(readFileSync(join(out, "nessa-terminal-helper"), "utf8"), "helper")
})

test("Windows assembly omits the Unix terminal helper without Ghostty", (t) => {
  const { out, root, target } = fixture(t)
  writeFileSync(join(target, "release/nessa.exe"), "gateway", { mode: 0o755 })
  writeFileSync(join(target, "release/nessa-mcp.exe"), "mcp", { mode: 0o755 })
  const calls = []
  const manifest = assembleDesktopRuntime({
    environment: {},
    root,
    out,
    executables: runtimeExecutables("win32"),
    run(command, args, options = {}) {
      calls.push({ command, args })
      if (command === "rustc") return "rustc 1.90.0\nhost: x86_64-pc-windows-msvc\n"
      return fakeCommands(target, [])(command, args, options)
    },
    prepareNode({ executable, out: runtime }) {
      writeFileSync(join(runtime, executable), "node", { mode: 0o755 })
      writeFileSync(join(runtime, "NODE-LICENSE"), "license")
      return "26.8.1"
    },
    finalizeExecutables() {},
  })
  assert.deepEqual(manifest.executables, ["node.exe", "nessa.exe", "nessa-mcp.exe"])
  assert.ok(!calls.some(({ args }) => args.includes("nessa-terminal-helper")))
})
