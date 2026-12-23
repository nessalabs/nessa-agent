import assert from "node:assert/strict"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, test } from "node:test"
import {
  SANDBOX_RUNNERS_RECORD,
  sandbox,
  sandboxRecords,
  sandboxRunnerPids,
  startForwardBridge,
  writeSandboxWrapper,
} from "./sandbox.ts"

describe("world.sandbox.root helpers and harness", () => {
  test("sandboxRunnerPids parses {pid} {started} format and ignores invalid or empty entries", () => {
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-pids-"))
    try {
      assert.deepEqual(sandboxRunnerPids(dir), [])
      mkdirSync(join(dir, "instances", "sb-b"), { recursive: true })
      mkdirSync(join(dir, "instances", "sb-a"), { recursive: true })
      mkdirSync(join(dir, "instances", "sb-bad"), { recursive: true })
      mkdirSync(join(dir, "instances", "sb-empty"), { recursive: true })
      writeFileSync(join(dir, "instances", "sb-b", "runner.pid"), "2002 987654321\n")
      writeFileSync(join(dir, "instances", "sb-a", "runner.pid"), "1001 123456789\n")
      writeFileSync(join(dir, "instances", "sb-bad", "runner.pid"), "not-a-pid 123\n")
      writeFileSync(join(dir, "instances", "sb-empty", "runner.pid"), "   \n")
      assert.deepEqual(sandboxRunnerPids(dir), [
        { instance: "sb-a", pid: 1001 },
        { instance: "sb-b", pid: 2002 },
      ])
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  test("sandboxRecords exposes gateway.health and sandbox.runners", async () => {
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-rec-"))
    try {
      mkdirSync(join(dir, "instances", "sb-1"), { recursive: true })
      writeFileSync(join(dir, "instances", "sb-1", "runner.pid"), "4242 555555")
      const records = sandboxRecords("http://127.0.0.1:1", dir)
      assert.deepEqual(records.records, ["gateway.health", SANDBOX_RUNNERS_RECORD])
      const rows = await records.rows(SANDBOX_RUNNERS_RECORD)
      assert.deepEqual(rows, [
        {
          record: SANDBOX_RUNNERS_RECORD,
          key: ["sb-1"],
          value: { instance: "sb-1", pid: 4242 },
        },
      ])
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  test("writeSandboxWrapper wires sandbox-netns-inside.ts and startForwardBridge closes cleanly even with an active socket", async () => {
    const { connect, createServer } = await import("node:net")
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-wrap-"))
    const upstream = createServer(() => {})
    await new Promise<void>((resolve) => upstream.listen(0, "127.0.0.1", () => resolve()))
    const port = (upstream.address() as { port: number }).port
    try {
      const socket = join(dir, `forward-${port}.sock`)
      const bridge = await startForwardBridge(port, socket)
      const wrapper = writeSandboxWrapper(dir, "/opt/nessa-sandbox-runner", [bridge])
      const text = readFileSync(wrapper, "utf8")
      assert.match(text, /unshare -m --propagation private/)
      assert.match(text, /unshare -n --pid --fork --kill-child --mount-proc/)
      assert.match(text, /sandbox-netns-inside\.ts/)
      assert.match(text, /mktemp -u '[^']*netns-ready\.XXXXXX'/)
      assert.ok(text.indexOf("mktemp -u") < text.indexOf("unshare -n"))
      assert.match(text, /'\/opt\/nessa-sandbox-runner'/)

      assert.equal(existsSync(socket), true)
      const client = connect(socket)
      await new Promise<void>((resolve) => client.once("connect", () => resolve()))
      await bridge.close()
      client.destroy()
    } finally {
      await new Promise<void>((resolve) => upstream.close(() => resolve()))
      rmSync(dir, { recursive: true, force: true })
    }
  })

  test("writeSandboxWrapper installs each agent in the sandbox and answers at a forward's own address", () => {
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-agents-"))
    try {
      const agent = {
        kind: "claude" as const,
        control: "/worlds/one/agents/claude",
        command: "/usr/bin/node",
        stagedRuntime: ["mock's agent.js"],
        args: ["--control", "/worlds/one/agents/claude"],
      }
      const text = readFileSync(
        writeSandboxWrapper(
          dir,
          "/opt/nessa-sandbox-runner",
          [
            { port: 80, socket: "/run/local.sock" },
            { address: "203.0.113.10", port: 443, socket: "/run/site.sock" },
          ],
          { agents: [agent], steps: ["echo prepared"] },
        ),
        "utf8",
      )
      assert.match(
        text,
        /127\.0\.0\.1:80@\/run\/local\.sock,203\.0\.113\.10:443@\/run\/site\.sock/,
      )
      assert.equal(text.match(/ip addr add/g)?.length, 1)
      assert.match(text, /"\$view"'\/opt\/nessa\/agents\/claude\/claude-agent-acp'/)
      assert.ok(text.indexOf("echo prepared") < text.indexOf("unshare -n"))
      assert.equal(
        readFileSync(join(dir, "agent-claude"), "utf8"),
        `#!/bin/sh\nexec '/usr/bin/node' 'mock'\\''s agent.js' '--control' '/worlds/one/agents/claude'\n`,
      )
      assert.throws(
        () =>
          writeSandboxWrapper(dir, "/opt/nessa-sandbox-runner", [], {
            agents: [{ ...agent, kind: "opencode" }],
          }),
        /no opencode agent runs in a sandbox/,
      )
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  test("prepare refuses non-root, missing runner, and cleans bridges and directories on failure", async () => {
    const root = mkdtempSync(join(tmpdir(), "eval-sandbox-fail-"))
    const fakeBinary = join(root, "nessa")
    const fakeRunner = join(root, "nessa-sandbox-runner")
    writeFileSync(fakeBinary, "")
    writeFileSync(fakeRunner, "")
    const context = {
      worldId: "w-sb",
      controlDir: join(root, "control"),
      build: "stress" as const,
      run: () => ({ status: 1, stdout: "", stderr: "auth fail" }),
      runUntil: async () => ({ status: 1, stdout: "", stderr: "auth fail" }),
    }
    try {
      await assert.rejects(
        sandbox({
          executable: fakeBinary,
          runnerExecutable: fakeRunner,
          isRoot: () => false,
        }).prepare(context),
        /require root/,
      )
      await assert.rejects(
        sandbox({
          executable: fakeBinary,
          runnerExecutable: join(root, "missing-runner"),
          isRoot: () => true,
        }).prepare(context),
        /no sandbox runner/,
      )
      await assert.rejects(
        sandbox({
          executable: fakeBinary,
          runnerExecutable: fakeRunner,
          isRoot: () => true,
        }).prepare(context),
        /provisioning failed: auth fail/,
      )
      assert.equal(existsSync(join(root, "sandbox")), false)
      assert.equal(existsSync(join(root, "gateway")), false)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })
})
