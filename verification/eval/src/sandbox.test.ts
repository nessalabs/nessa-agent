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
  test("sandboxRunnerPids reads valid runner PIDs and ignores invalid or missing entries", () => {
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-pids-"))
    try {
      assert.deepEqual(sandboxRunnerPids(dir), [])
      mkdirSync(join(dir, "instances", "sb-b"), { recursive: true })
      mkdirSync(join(dir, "instances", "sb-a"), { recursive: true })
      mkdirSync(join(dir, "instances", "sb-bad"), { recursive: true })
      writeFileSync(join(dir, "instances", "sb-b", "runner.pid"), "2002\n")
      writeFileSync(join(dir, "instances", "sb-a", "runner.pid"), "1001\n")
      writeFileSync(join(dir, "instances", "sb-bad", "runner.pid"), "not-a-pid\n")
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
      writeFileSync(join(dir, "instances", "sb-1", "runner.pid"), "4242")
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

  test("writeSandboxWrapper writes executable netns wrapper and startForwardBridge binds and closes cleanly", async () => {
    const dir = mkdtempSync(join(tmpdir(), "eval-sandbox-wrap-"))
    try {
      const wrapper = writeSandboxWrapper(dir, "/opt/nessa-sandbox-runner")
      const text = readFileSync(wrapper, "utf8")
      assert.match(text, /unshare -m --propagation private/)
      assert.match(text, /unshare -n/)
      assert.match(text, /'\/opt\/nessa-sandbox-runner'/)

      const socket = join(dir, "forward-1234.sock")
      const bridge = await startForwardBridge(1234, socket)
      assert.equal(existsSync(socket), true)
      await bridge.close()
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
