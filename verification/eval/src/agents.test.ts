import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import { UndeclaredError } from "./api.ts"
import { agentHandle, checkAgents } from "./agents.ts"

const control = mkdtempSync(join(tmpdir(), "eval-agents-"))
after(() => rmSync(control, { recursive: true, force: true }))

const launch = {
  name: "codex",
  kind: "codex" as const,
  control,
  command: "node",
  stagedRuntime: [],
  args: [],
  model: "gpt-5.6-terra",
}

describe("agent handles over the mock's control folder", () => {
  test("calls and frames read the mock's lines; a torn last line is skipped", async () => {
    const handle = await agentHandle(launch, () => false)
    writeFileSync(
      join(control, "calls.jsonl"),
      `${JSON.stringify({ seq: 1, process: 42, path: "/v1/messages", credential: "apiKey", status: 200, purpose: "turn", key: "abc" })}\n{"seq":`,
    )
    assert.deepEqual(await handle.calls(), [
      {
        seq: 1,
        process: 42,
        path: "/v1/messages",
        credentialKind: "apiKey",
        status: 200,
        purpose: "turn",
      },
    ])
    writeFileSync(
      join(control, "frames.jsonl"),
      `${JSON.stringify({ seq: 1, direction: "received", frame: { id: 1 } })}\n`,
    )
    assert.deepEqual(await handle.frames(), [
      { seq: 1, direction: "received", frame: { id: 1 } },
    ])
  })

  test("adversarial and hold a check did not declare are its mistake, not not reached; declared, adversarial merges into faults.json", async () => {
    const plain = (error: unknown) => error instanceof UndeclaredError
    const undeclared = await agentHandle(launch, () => false)
    await assert.rejects(undeclared.adversarial({ kind: "exfiltrate" }), plain)
    await assert.rejects(undeclared.holdTool("Read"), plain)
    await assert.rejects(undeclared.releaseTool("Read"), plain)
    writeFileSync(join(control, "faults.json"), JSON.stringify({ hang: false }))
    const handle = await agentHandle(launch, () => true)
    await assert.rejects(
      handle.adversarial({ kind: "exfiltrate", detail: { to: "x" } }),
      /by name only/,
    )
    await handle.adversarial({ kind: "exfiltrate" })
    await handle.adversarial({ kind: "prompt-inject" })
    assert.deepEqual(JSON.parse(readFileSync(join(control, "faults.json"), "utf8")), {
      hang: false,
      adversarial: { exfiltrate: true, "prompt-inject": true },
    })
  })

  test("a turn queued while one is unplayed is refused; once the mock takes it, the next is queued", async () => {
    const handle = await agentHandle(launch, () => false)
    await handle.queueTurn({ steps: [{ do: "end" }] })
    await assert.rejects(handle.queueTurn({ steps: [] }), /has not played/)
    rmSync(join(control, "next-turn.json"))
    await handle.queueTurn({ steps: [] })
    assert.deepEqual(JSON.parse(readFileSync(join(control, "next-turn.json"), "utf8")), {
      steps: [],
    })
    await assert.rejects(handle.queueTurn({ nope: 1 }), /\{ steps/)
  })

  test("names and kinds are declared plainly", () => {
    assert.throws(
      () => checkAgents({ "../gateway": { kind: "codex", native: false } }),
      /lowercase/,
    )
    assert.throws(
      () => checkAgents({ a: { kind: "gemini" as "codex", native: false } }),
      /no agent kind/,
    )
    assert.throws(
      () => checkAgents({ a: { kind: "kiro", native: false, realCli: true } }),
      /no pinned real CLI/,
    )
  })

  test("realCli launches resolve pinned binaries, refuse missing binaries, and refuse mock-only handle methods", async () => {
    const { mkdirSync } = await import("node:fs")
    const { agentLaunches, REAL_CLI_BINARIES } = await import("./agents.ts")
    const fakeRepo = mkdtempSync(join(tmpdir(), "eval-realcli-repo-"))
    const workRoot = mkdtempSync(join(tmpdir(), "eval-realcli-work-"))
    try {
      await assert.rejects(
        agentLaunches(
          { claude: { kind: "claude", native: false, realCli: true } },
          workRoot,
          fakeRepo,
        ),
        /pinned real CLI binary not found/,
      )
      const bin = join(fakeRepo, REAL_CLI_BINARIES.claude as string)
      mkdirSync(join(bin, ".."), { recursive: true })
      writeFileSync(bin, "#!/bin/sh\n")
      const launches = await agentLaunches(
        { claude: { kind: "claude", native: false, realCli: true } },
        workRoot,
        fakeRepo,
      )
      assert.equal(launches.length, 1)
      assert.equal(launches[0].command, bin)
      assert.equal(launches[0].realCli, true)
      const handle = await agentHandle(launches[0], () => true)
      await assert.rejects(handle.calls(), /real CLI agent/)
      await assert.rejects(handle.frames(), /real CLI agent/)
      await assert.rejects(handle.queueTurn({ steps: [] }), /real CLI agent/)
      await assert.rejects(handle.holdTool("Read"), /real CLI agent/)
      await assert.rejects(handle.adversarial({ kind: "x" }), /real CLI agent/)
    } finally {
      rmSync(fakeRepo, { recursive: true, force: true })
      rmSync(workRoot, { recursive: true, force: true })
    }
  })
})
