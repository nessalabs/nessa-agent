import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { createServer } from "node:http"
import { dirname, join } from "node:path"
import { after, describe, test } from "node:test"
import type {
  ClockHandle,
  GatewayEndpoint,
  HarnessVariant,
  ProcessContext,
  ProcessSpec,
  RecordSource,
  RecordSourceFactory,
} from "./api.ts"
import { NotReachedError, UndeclaredError } from "./api.ts"
import { systemCapabilityEnv } from "./capabilities.ts"
import { systemProcesses } from "./process.ts"
import { realTimer } from "./time.ts"
import { activeWorlds, gatedClock, startWorld, WorldStartError } from "./world.ts"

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
        gateway: {
          url,
          ownerTokenFile: tokenFile,
          appTokenFile: tokenFile,
          directory: scratch,
          namespace: scratch,
        },
        records: { records: [], rows: async () => [] },
        dispose: async () => {
          disposed.count += 1
        },
        processes,
        command: {
          process: processes[0]?.name ?? "gateway",
          executable: process.execPath,
          env: { PATH: process.env.PATH ?? "" },
        },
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

  const withLocal = {
    ...dependencies,
    capabilities: {
      ...systemCapabilityEnv(),
      platform: "linux" as const,
      gatewayBinary: () => ({ path: "/bin/true", found: true }),
    },
  }

  const area =
    (records: readonly string[], seen: GatewayEndpoint[]): RecordSourceFactory =>
    (gateway): RecordSource => {
      seen.push(gateway)
      return {
        records,
        rows: async (record) => [{ record, key: [1], value: gateway.url }],
      }
    }

  test("the implicit owner sends the owner token; people a check declares sign in at start, and a gateway that cannot sign them in means could not start", async () => {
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
        { needs: [], gateway: variant([], disposed, url) },
        dependencies,
      )
      try {
        assert.equal((await owner.person("owner").request("/health")).status, 200)
        assert.throws(() => owner.person("owner").principalId, /declare people/)
      } finally {
        await owner.stop()
      }
      assert.deepEqual(seen, ["Bearer owner-secret"])
      const before = activeWorlds().length
      await assert.rejects(
        startWorld(
          {
            needs: [],
            gateway: variant([], disposed, url),
            people: { owner: { role: "owner" }, guest: { role: "member" } },
          },
          withLocal,
        ),
        (error) => {
          assert.ok(error instanceof WorldStartError)
          assert.match(error.report.problems.join("\n"), /people could not sign in/)
          return true
        },
      )
      assert.equal(activeWorlds().length, before)
      assert.equal(disposed.count, 2)
    } finally {
      server.close()
    }
  })

  test("an area's record sources are given the gateway and read beside the harness's own", async () => {
    const seen: GatewayEndpoint[] = []
    const world = await startWorld(
      {
        needs: [],
        gateway: variant([], { count: 0 }, "http://127.0.0.1:9"),
        records: [area(["turns.queue"], seen), area(["turns.audit"], seen)],
      },
      withLocal,
    )
    try {
      assert.deepEqual(world.records.records, ["turns.queue", "turns.audit"])
      assert.deepEqual(await world.records.read("turns.audit"), [
        { record: "turns.audit", key: [1], value: "http://127.0.0.1:9" },
      ])
      assert.deepEqual(
        seen.map((gateway) => gateway.url),
        ["http://127.0.0.1:9", "http://127.0.0.1:9"],
      )
    } finally {
      await world.stop()
    }
  })

  test("two sources that read the same record are refused, and the world is released", async () => {
    const disposed = { count: 0, contexts: [] as ProcessContext[] }
    const before = activeWorlds().length
    await assert.rejects(
      startWorld(
        {
          needs: [],
          gateway: variant([], disposed),
          records: [area(["turns.queue"], []), area(["turns.queue"], [])],
        },
        withLocal,
      ),
      /two record sources read the record turns.queue/,
    )
    assert.equal(activeWorlds().length, before)
    assert.equal(disposed.count, 1)
    assert.ok(!existsSync(dirname(disposed.contexts[0].controlDir)))
  })

  test("record sources need records.read and a gateway", async () => {
    await assert.rejects(
      startWorld(
        { needs: [], gateway: variant([], { count: 0 }), records: [area([], [])] },
        {
          ...dependencies,
          capabilities: {
            ...withLocal.capabilities,
            gatewayBinary: () => ({ path: "/missing", found: false }),
          },
        },
      ),
      (error) =>
        error instanceof NotReachedError && error.missing.includes("records.read"),
    )
    await assert.rejects(
      startWorld({ needs: [], records: [area([], [])] }, withLocal),
      /record sources read a gateway/,
    )
  })

  test("a fault proxy asked of a world with no gateway is a mistake in the check", async () => {
    await assert.rejects(
      startWorld({ needs: ["fault.proxy"] }, withLocal),
      /fault proxy stands in front of a gateway/,
    )
  })

  test("people without exactly one owner are refused before the world creates anything", async () => {
    const disposed = { count: 0, contexts: [] as ProcessContext[] }
    const before = activeWorlds().length
    await assert.rejects(
      startWorld(
        {
          needs: [],
          gateway: variant([], disposed),
          people: { guest: { role: "member" } },
        },
        withLocal,
      ),
      /exactly one owner/,
    )
    assert.equal(disposed.contexts.length, 0)
    assert.equal(disposed.count, 0)
    assert.equal(activeWorlds().length, before)
  })

  test("agent declarations are checked before the world creates anything: two agents of one kind, agents with no gateway, and kinds whose mock is not launched yet", async () => {
    const disposed = { count: 0, contexts: [] as ProcessContext[] }
    const noMock = {
      ...withLocal,
      capabilities: {
        ...withLocal.capabilities,
        packageRoot: () => ({ error: "not installed" }),
      },
    }
    for (const mistake of [
      startWorld({ needs: ["world.window.chromium"] }, noMock),
      startWorld(
        {
          needs: [],
          gateway: variant([], disposed),
          agents: {
            a: { kind: "codex", native: false },
            b: { kind: "codex", native: false },
          },
        },
        noMock,
      ),
      startWorld({ needs: [], agents: { a: { kind: "codex", native: false } } }, noMock),
    ])
      await assert.rejects(mistake, (error) => !(error instanceof NotReachedError))
    await assert.rejects(
      startWorld(
        {
          needs: [],
          gateway: variant([], disposed),
          agents: {
            a: { kind: "codex", native: false },
            b: { kind: "codex", native: false },
          },
        },
        withLocal,
      ),
      /both codex/,
    )
    await assert.rejects(
      startWorld(
        { needs: [], agents: { a: { kind: "codex", native: false } } },
        withLocal,
      ),
      /agents run on a gateway/,
    )
    await assert.rejects(
      startWorld(
        { needs: ["world.local", "world.window.host"], gateway: variant([], disposed) },
        withLocal,
      ),
      /a desktop host is a window's/,
    )
    await assert.rejects(
      startWorld(
        {
          needs: [],
          gateway: variant([], disposed),
          agents: { a: { kind: "opencode", native: true } },
        },
        withLocal,
      ),
      (error) =>
        error instanceof NotReachedError && error.missing.includes("agent.mock.native"),
    )
    assert.equal(disposed.contexts.length, 0)
  })

  test("a world's agents get a control folder under its root and a launch of the pinned mock, handed to the gateway it prepares", async () => {
    const disposed = { count: 0, contexts: [] as ProcessContext[] }
    const world = await startWorld(
      {
        needs: [],
        gateway: variant([], disposed),
        agents: { codex: { kind: "codex", native: false } },
      },
      withLocal,
    )
    try {
      const [launch] = disposed.contexts[0].agents ?? []
      assert.equal(launch.name, "codex")
      assert.equal(launch.control, join(world.root, "agents", "codex"))
      assert.ok(existsSync(launch.control))
      assert.equal(launch.command, process.execPath)
      assert.match(launch.stagedRuntime[0] ?? "", /mock-codex\.js$/)
      assert.deepEqual(launch.args.slice(0, 3), ["acp", "--control", launch.control])
      assert.equal(launch.model, "gpt-5.6-terra")
      assert.equal(world.agent("codex").kind, "codex")
      assert.throws(() => world.agent("claude"), /no agent named claude/)
    } finally {
      await world.stop()
    }
  })

  test("a window asked of a world that declared none is a mistake in the check, not a capability not reached", async () => {
    const world = await startWorld(
      { needs: [], gateway: variant([], { count: 0 }) },
      dependencies,
    )
    try {
      for (const engine of [undefined, "webkit" as const])
        await assert.rejects(world.person("owner").window(engine), (error) => {
          assert.ok(!(error instanceof NotReachedError))
          assert.match(String(error), /declare needs/)
          return true
        })
    } finally {
      await world.stop()
    }
  })

  test("reading effects the check did not declare is an error, not a green skip", async () => {
    const world = await startWorld({ needs: [] }, dependencies)
    try {
      for (const read of [() => world.effects.all(), () => world.effects.since(0)])
        await assert.rejects(read(), (error) => {
          assert.ok(error instanceof UndeclaredError)
          assert.equal(error.capability, "effects.canary")
          return true
        })
    } finally {
      await world.stop()
    }
  })

  test("a one-shot gateway run in flight is killed when the world stops, a run asked after the stop is refused, and faults never pick the window browser", async () => {
    const disposed = { count: 0 }
    const world = await startWorld(
      { needs: [], gateway: variant([idle("gateway")], disposed) },
      dependencies,
    )
    const started = world.server.run(
      ["-e", "console.log('up'); setInterval(() => {}, 1e6)"],
      {
        timeoutMs: 60_000,
      },
    )
    await new Promise((resolve) => setTimeout(resolve, 300))
    const report = await world.stop()
    assert.deepEqual(report.problems, [])
    assert.equal((await started).status, null)
    await assert.rejects(world.server.run(["-e", "0"]), /stopping/)
    assert.deepEqual(world.faults.processes(), ["gateway"])
  })

  test("a one-shot gateway run is killed at its timeout", async () => {
    const world = await startWorld(
      { needs: [], gateway: variant([idle("gateway")], { count: 0 }) },
      dependencies,
    )
    try {
      const result = await world.server.run(["-e", "setInterval(() => {}, 1e6)"], {
        timeoutMs: 200,
      })
      assert.equal(result.status, null)
      const quick = await world.server.run(["-e", "process.exit(3)"])
      assert.equal(quick.status, 3)
    } finally {
      assert.deepEqual((await world.stop()).problems, [])
    }
  })

  test("server.restart runs whileStopped strictly after exit and before relaunch, and stops cleanly if it throws", async () => {
    const world = await startWorld(
      { needs: [], gateway: variant([idle("gateway")], { count: 0 }) },
      dependencies,
    )
    try {
      const before = world.supervisor.child("gateway")
      assert.ok(before)
      assert.equal(before.exitStatus(), undefined)
      const firstPid = before.pid

      const events: string[] = []
      await world.server.restart({
        whileStopped: async () => {
          const stopped = world.supervisor.child("gateway")
          assert.ok(stopped)
          assert.equal(stopped.pid, firstPid)
          assert.notEqual(stopped.exitStatus(), undefined)
          events.push("whileStopped")
        },
      })
      assert.deepEqual(events, ["whileStopped"])
      const after = world.supervisor.child("gateway")
      assert.ok(after)
      assert.notEqual(after.pid, firstPid)
      assert.equal(after.exitStatus(), undefined)
      const secondPid = after.pid

      await assert.rejects(
        world.server.restart({
          whileStopped: () => {
            throw new Error("whileStopped boom")
          },
        }),
        /whileStopped boom/,
      )
      const stillStopped = world.supervisor.child("gateway")
      assert.ok(stillStopped)
      assert.equal(stillStopped.pid, secondPid)
      assert.notEqual(stillStopped.exitStatus(), undefined)
    } finally {
      assert.deepEqual((await world.stop()).problems, [])
    }
  })
})

describe("eval build selection", () => {
  test("a world that needs an eval feature checks for the eval binary, and one that needs none for the stress binary", async () => {
    const { buildFor, builtAs, evalFeatures } = await import("./world.ts")
    assert.equal(buildFor(["world.local", "fault.kill"]), "stress")
    assert.equal(buildFor(["world.local", "fault.flags"]), "eval")
    assert.deepEqual(
      evalFeatures(["clock.warp.monotonic", "clock.jitter", "fault.slowStore"]),
      ["sim-clock", "slow-store"],
    )
    const env = {
      ...systemCapabilityEnv(),
      gatewayBinary: (build: "stress" | "eval" = "stress") => ({
        path: build,
        found: build === "eval",
      }),
    }
    assert.deepEqual(builtAs(env, "eval").gatewayBinary(), { path: "eval", found: true })
    assert.deepEqual(builtAs(env, "stress").gatewayBinary(), {
      path: "stress",
      found: false,
    })
  })
})

describe("the world's clock", () => {
  test("a warp asked to reach agents or windows is not reached, since only the gateway acknowledges, whatever is built", async () => {
    const nothingBuilt = {
      ...dependencies,
      capabilities: {
        ...systemCapabilityEnv(),
        gatewayBinary: () => ({ path: "/nonexistent/nessa", found: false }),
        exists: () => false,
      },
    }
    await assert.rejects(
      startWorld(
        { needs: [], clock: { kind: "sim", reaches: "gateway+agents" } },
        nothingBuilt,
      ),
      (error: unknown) =>
        error instanceof NotReachedError &&
        error.missing.length === 0 &&
        /agents and windows do not acknowledge it yet/.test(error.reason ?? ""),
    )
  })

  test("[EVALWORLD-015|test|warp-refused-where-a-bound-crate-runs] a world warps only the kinds it named, so the start's clash check covers every warp it can make", async () => {
    const warped: string[] = []
    const sim: ClockHandle = {
      kind: "sim",
      warps: ["monotonic", "wall"],
      wallNow: () => 1_700_000_000_000,
      warp: async (kind, ms) => {
        warped.push(`${kind} ${ms}`)
      },
      bridge: async () => {},
    }
    const clock = gatedClock(sim, ["world.sandbox.root", "clock.warp.monotonic"])
    assert.deepEqual(clock.warps, ["monotonic"])
    assert.equal(clock.wallNow(), 1_700_000_000_000)
    await clock.warp("monotonic", 1_000)
    await assert.rejects(
      clock.warp("wall", 1_000),
      (error: unknown) =>
        error instanceof UndeclaredError && error.capability === "clock.warp.wall",
    )
    assert.deepEqual(warped, ["monotonic 1000"])
  })
})
