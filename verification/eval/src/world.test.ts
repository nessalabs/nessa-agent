import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { createServer } from "node:http"
import { dirname, join } from "node:path"
import { after, describe, test } from "node:test"
import type { HarnessVariant, ProcessContext, ProcessSpec } from "./api.ts"
import { NotReachedError } from "./api.ts"
import { systemCapabilityEnv } from "./capabilities.ts"
import { systemProcesses } from "./process.ts"
import { realTimer } from "./time.ts"
import { activeWorlds, startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-world-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

const dependencies = {
  processes: systemProcesses(),
  timer: realTimer(),
  capabilities: systemCapabilityEnv(),
}

function variant(
  processes: readonly ProcessSpec[],
  disposed: { count: number; contexts?: ProcessContext[] },
  url = "http://127.0.0.1:1",
): HarnessVariant {
  const tokenFile = join(scratch, "owner.token")
  writeFileSync(tokenFile, "owner-secret")
  return {
    name: "local",
    provides: [],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: false,
    },
    prepare: async (context) => {
      disposed.contexts?.push(context)
      return {
        gateway: { url, ownerTokenFile: tokenFile, directory: scratch },
        records: { records: [], rows: async () => [] },
        dispose: async () => {
          disposed.count += 1
        },
        processes,
      }
    },
  }
}

const idle = (name: string): ProcessSpec => ({
  name,
  needs: [],
  command: process.execPath,
  args: ["-e", "setInterval(() => {}, 1e6)"],
  env: {},
  ready: async () => {},
})

describe("eval world", { skip: worldless }, () => {
  test("a supervisor start that throws stops the world, disposes the harness and removes its root", async () => {
    const disposed = { count: 0, contexts: [] as ProcessContext[] }
    const before = activeWorlds().length
    await assert.rejects(
      startWorld(
        { needs: [], gateway: variant([idle("gateway"), idle("gateway")], disposed) },
        dependencies,
      ),
      /two processes are named gateway/,
    )
    assert.equal(activeWorlds().length, before)
    assert.equal(disposed.count, 1)
    assert.equal(disposed.contexts.length, 1)
    assert.ok(!existsSync(dirname(disposed.contexts[0].controlDir)))
  })

  test("negative control: a world that starts is active until it stops, and its root goes with it", async () => {
    const disposed = { count: 0 }
    const world = await startWorld(
      { needs: [], gateway: variant([idle("gateway")], disposed) },
      dependencies,
    )
    assert.ok(activeWorlds().includes(world))
    assert.ok(existsSync(world.controlDir))
    assert.ok(world.controlDir.startsWith(`${world.root}/`))
    assert.deepEqual(await world.stop(), { verdict: "pass", problems: [] })
    assert.ok(!activeWorlds().includes(world))
    assert.ok(!existsSync(world.root))
    assert.equal(disposed.count, 1)
  })

  test("a person who is not the owner is refused rather than sent with the owner's token; negative control: the owner sends it", async () => {
    const disposed = { count: 0 }
    const seen: string[] = []
    const server = createServer((request, response) => {
      seen.push(request.headers.authorization ?? "")
      response.end("ok")
    })
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
    const address = server.address()
    const url = `http://127.0.0.1:${typeof address === "object" && address !== null ? address.port : 0}`
    try {
      const owner = await startWorld(
        {
          needs: [],
          gateway: variant([], disposed, url),
          people: { owner: { admin: true } },
        },
        dependencies,
      )
      try {
        assert.equal((await owner.person("owner").request("/health")).status, 200)
      } finally {
        await owner.stop()
      }
      assert.deepEqual(seen, ["Bearer owner-secret"])
      const world = await startWorld(
        {
          needs: [],
          gateway: variant([], disposed, url),
          people: { guest: { admin: false } },
        },
        dependencies,
      )
      try {
        await assert.rejects(world.person("guest").request("/health"), (error) => {
          assert.ok(error instanceof NotReachedError)
          assert.deepEqual(error.missing, ["people.many"])
          return true
        })
      } finally {
        await world.stop()
      }
      const plain = await startWorld(
        {
          needs: [],
          gateway: variant([], disposed, url),
          people: { owner: { admin: false } },
        },
        dependencies,
      )
      try {
        await assert.rejects(plain.person("owner").request("/health"), (error) => {
          assert.ok(error instanceof NotReachedError)
          assert.deepEqual(error.missing, ["people.many"])
          return true
        })
      } finally {
        await plain.stop()
      }
      assert.equal(seen.length, 1)
    } finally {
      server.close()
    }
  })
})
