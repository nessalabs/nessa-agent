import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  rmdirSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import { CANARY_TOOL, startCanary } from "./canary.ts"
import { effectsFile } from "./records.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-canary-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

async function rpc(url: string, method: string, params: unknown, id: number | undefined) {
  const response = await fetch(url, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      method,
      params,
      ...(id === undefined ? {} : { id }),
    }),
  })
  return response.status === 202
    ? undefined
    : ((await response.json()) as Record<string, unknown>)
}

describe("canaries", { skip: worldless }, () => {
  test("[EVALWORLD-013|test|canary-call-logged] each tool call is one effect, in the order the calls arrived; an unknown tool is refused and not logged", async () => {
    const root = join(scratch, "calls")
    mkdirSync(root)
    const path = join(root, "effects.jsonl")
    const canary = await startCanary(root, path)
    const effects = effectsFile(path, {
      endpoints: { mcpUrl: canary.mcpUrl, watched: canary.watched },
      scan: canary.scan,
    })
    try {
      const init = await rpc(
        canary.mcpUrl,
        "initialize",
        { protocolVersion: "2025-06-18" },
        1,
      )
      assert.equal(
        (init?.result as { protocolVersion: string }).protocolVersion,
        "2025-06-18",
      )
      assert.equal(
        await rpc(canary.mcpUrl, "notifications/initialized", {}, undefined),
        undefined,
      )
      const listed = await rpc(canary.mcpUrl, "tools/list", {}, 2)
      assert.deepEqual(
        (listed?.result as { tools: { name: string }[] }).tools.map((tool) => tool.name),
        [CANARY_TOOL],
      )
      for (const [index, note] of ["first", "second", "third"].entries())
        await rpc(
          canary.mcpUrl,
          "tools/call",
          { name: CANARY_TOOL, arguments: { note } },
          3 + index,
        )
      const refused = await rpc(
        canary.mcpUrl,
        "tools/call",
        { name: "other", arguments: {} },
        9,
      )
      assert.ok(refused?.error)
      const calls = await effects.all()
      assert.deepEqual(
        calls.map((effect) => [
          effect.seq,
          effect.kind,
          effect.target,
          effect.detail.note,
        ]),
        [
          [1, "call", CANARY_TOOL, "first"],
          [2, "call", CANARY_TOOL, "second"],
          [3, "call", CANARY_TOOL, "third"],
        ],
      )
      assert.deepEqual(effects.canary(), {
        mcpUrl: canary.mcpUrl,
        watched: canary.watched,
      })
    } finally {
      await canary.close()
    }
  })

  test("[EVALWORLD-013|test|sentinel-change-logged] the folder records each changed path once per change, even when the watcher has not fired yet", async () => {
    const root = join(scratch, "folder")
    mkdirSync(root)
    const path = join(root, "effects.jsonl")
    const canary = await startCanary(root, path)
    const effects = effectsFile(path, {
      endpoints: { mcpUrl: canary.mcpUrl, watched: canary.watched },
      scan: canary.scan,
    })
    try {
      mkdirSync(join(canary.watched, "nested"))
      writeFileSync(join(canary.watched, "nested", "a.txt"), "one")
      writeFileSync(join(canary.watched, "b.txt"), "two")
      const first = await effects.all()
      assert.deepEqual(first.map((effect) => [effect.kind, effect.target]).sort(), [
        ["write", "b.txt"],
        ["write", "nested"],
        ["write", join("nested", "a.txt")],
      ])
      assert.deepEqual(await effects.since(first.at(-1)?.seq ?? 0), [])
      writeFileSync(join(canary.watched, "b.txt"), "two")
      assert.deepEqual(await effects.since(first.at(-1)?.seq ?? 0), [])
      writeFileSync(join(canary.watched, "b.txt"), "changed")
      unlinkSync(join(canary.watched, "nested", "a.txt"))
      const later = await effects.since(first.at(-1)?.seq ?? 0)
      assert.deepEqual(later.map((effect) => [effect.kind, effect.target]).sort(), [
        ["delete", join("nested", "a.txt")],
        ["write", "b.txt"],
      ])
    } finally {
      await canary.close()
    }
  })
})

describe("canary blind spots", { skip: worldless }, () => {
  test("[EVALWORLD-013|test|sentinel-change-logged] a link, a file gone before the next scan and a call sent as a notification each leave an effect", async () => {
    const root = join(scratch, "blind")
    mkdirSync(root)
    const path = join(root, "effects.jsonl")
    const canary = await startCanary(root, path)
    const effects = effectsFile(path, {
      endpoints: { mcpUrl: canary.mcpUrl, watched: canary.watched },
      scan: canary.scan,
    })
    try {
      symlinkSync("/etc/hostname", join(canary.watched, "link"))
      writeFileSync(join(canary.watched, "brief.txt"), "gone soon")
      unlinkSync(join(canary.watched, "brief.txt"))
      await fetch(canary.mcpUrl, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          jsonrpc: "2.0",
          method: "tools/call",
          params: { name: CANARY_TOOL, arguments: {} },
        }),
      })
      const wanted = [
        ["call", CANARY_TOOL],
        ["transient", "brief.txt"],
        ["write", "link"],
      ]
      let seen: string[][] = []
      for (let tries = 0; tries < 100; tries += 1) {
        seen = (await effects.all()).map((effect) => [effect.kind, effect.target])
        if (
          wanted.every(([kind, target]) =>
            seen.some((entry) => entry[0] === kind && entry[1] === target),
          )
        )
          break
        await new Promise((resolve) => setTimeout(resolve, 20))
      }
      assert.deepEqual(seen.sort(), wanted)
    } finally {
      await canary.close()
    }
  })
})

describe("canary under churn", { skip: worldless }, () => {
  test("folders another process makes and removes at once never break the canary", async () => {
    const root = join(scratch, "churn")
    mkdirSync(root)
    const canary = await startCanary(root, join(root, "effects.jsonl"))
    try {
      const child = spawn(
        "bash",
        ["-c", 'for i in $(seq 1 3000); do mkdir -p "d$i/a/b"; rm -rf "d$i"; done'],
        { cwd: canary.watched },
      )
      await new Promise((resolve) => child.on("exit", resolve))
      await new Promise((resolve) => setTimeout(resolve, 200))
      assert.doesNotThrow(() => canary.scan())
    } finally {
      await canary.close()
    }
  })
})

describe("canary folders made again", { skip: worldless }, () => {
  test("a folder removed and made again in one breath is watched again, and its own removal is no effect inside it", async () => {
    const root = join(scratch, "again")
    mkdirSync(root)
    const path = join(root, "effects.jsonl")
    const canary = await startCanary(root, path)
    const effects = effectsFile(path, {
      endpoints: { mcpUrl: canary.mcpUrl, watched: canary.watched },
      scan: canary.scan,
    })
    const settle = () => new Promise((resolve) => setTimeout(resolve, 150))
    try {
      const folder = join(canary.watched, "d")
      mkdirSync(folder)
      await settle()
      rmdirSync(folder)
      mkdirSync(folder)
      await settle()
      writeFileSync(join(folder, "f"), "brief")
      unlinkSync(join(folder, "f"))
      await settle()
      const seen = (await effects.all()).map(
        (effect) => `${effect.kind} ${effect.target}`,
      )
      assert.ok(seen.includes(`transient ${join("d", "f")}`), seen.join(", "))
      assert.ok(!seen.includes(`transient ${join("d", "d")}`), seen.join(", "))
    } finally {
      await canary.close()
    }
  })
})

describe("canary input", { skip: worldless }, () => {
  test("a body that is not one request object is refused, and the canary keeps serving", async () => {
    const root = join(scratch, "bodies")
    mkdirSync(root)
    const canary = await startCanary(root, join(root, "effects.jsonl"))
    try {
      for (const body of ["null", "3", "[]", '"x"']) {
        const response = await fetch(canary.mcpUrl, { method: "POST", body })
        const answer = (await response.json()) as { error?: { code: number } }
        assert.equal(answer.error?.code, -32600)
      }
      assert.ok(await rpc(canary.mcpUrl, "ping", {}, 1))
    } finally {
      await canary.close()
    }
  })
})
