import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import type { Capability, HarnessVariant } from "./api.ts"
import { NotReachedError } from "./api.ts"
import {
  agentPresent,
  capabilityNames,
  detect,
  missing,
  registry,
  repoRoot,
  type CapabilityEnv,
} from "./capabilities.ts"
import { AGENT_HANDLES } from "./agents.ts"
import { bridgePresent } from "./layout.ts"
import { systemProcesses } from "./process.ts"
import { realTimer } from "./time.ts"
import { startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

type Files = Record<string, string>

function fakeEnv(
  files: Files = {},
  options: { gateway?: boolean; mockAgents?: string } = {},
): CapabilityEnv {
  const root = "/repo"
  const has = (path: string) => Object.hasOwn(files, path)
  return {
    repoRoot: root,
    platform: "linux",
    gatewayBinary: () => (options.gateway ? "/repo/target/debug/nessa" : undefined),
    exists: (path) =>
      has(path) || Object.keys(files).some((file) => file.startsWith(`${path}/`)),
    readText: (path) => (has(path) ? files[path] : undefined),
    listDirectories: (path) => [
      ...new Set(
        Object.keys(files)
          .filter((file) => file.startsWith(`${path}/`))
          .map((file) => file.slice(path.length + 1).split("/")[0])
          .filter((name) => name.length > 0),
      ),
    ],
    listEntries: (path) => [
      ...new Set(
        Object.keys(files)
          .filter((file) => file.startsWith(`${path}/`))
          .map((file) => file.slice(path.length + 1).split("/")[0])
          .filter((name) => name.length > 0),
      ),
    ],
    packageRoot: (name) =>
      name === "@nessalabs/mock-agents" ? options.mockAgents : undefined,
  }
}

describe("capability registry", () => {
  test("names exactly the capabilities of the contract's table", () => {
    const doc = readFileSync(join(repoRoot, "docs/design/eval-suite.md"), "utf8")
    const table = doc.slice(doc.indexOf("## Capabilities"), doc.indexOf("## Clock seam"))
    const named = [...table.matchAll(/^\| (.+?) \| (E0|E2a|E2b|E3|E4|S1) \|/gm)].flatMap(
      (row) =>
        [...row[1].matchAll(/`([^`]+)`/g)].map((name) => [name[1], row[2]] as const),
    )
    assert.ok(named.length > 30)
    assert.deepEqual(
      Object.fromEntries(capabilityNames.map((name) => [name, registry[name].phase])),
      Object.fromEntries(named),
    )
  })

  test("E0 capabilities are present with a built gateway; later ones are absent", () => {
    const present = detect(
      fakeEnv(
        {
          "/repo/verification/eval/legacy/run.mjs": "",
        },
        { gateway: true },
      ),
    )
    const shipped: Capability[] = [
      "world.local",
      "records.read",
      "clock.real",
      "fault.kill",
      "legacy.stress",
      "legacy.pair",
      "legacy.chaos",
      "legacy.checks",
    ]
    assert.deepEqual(missing(shipped, present), [])
    assert.deepEqual(
      missing(
        ["agent.mock", "world.pair", "legacy.junit", "clock.warp.monotonic"],
        present,
      ),
      ["agent.mock", "world.pair", "legacy.junit", "clock.warp.monotonic"],
    )
  })

  test("without a built gateway, world.local and records.read are not reached", () => {
    const present = detect(fakeEnv())
    assert.deepEqual(missing(["world.local", "records.read", "clock.real"], present), [
      "world.local",
      "records.read",
    ])
  })

  test("records.read is present exactly when world.local is", () => {
    for (const gateway of [true, false]) {
      const present = detect(fakeEnv({}, { gateway }))
      assert.equal(present("records.read"), present("world.local"))
      assert.equal(present("records.read"), gateway)
    }
  })

  test("agent capabilities need the mock-agents manifest and the world's agent handles", () => {
    const manifests = {
      "/mock/capabilities/eval.json": JSON.stringify({ capabilities: ["agent.mock"] }),
      "/mock/capabilities/model.json": JSON.stringify({
        capabilities: ["agent.mock.native"],
      }),
    }
    const resolved = fakeEnv(manifests, { mockAgents: "/mock" })
    const unresolved = fakeEnv(manifests)
    const listed = (env: CapabilityEnv, handles: boolean) =>
      (["agent.mock", "agent.mock.native", "agent.modelClient"] as const).filter((name) =>
        agentPresent(name, env, handles),
      )
    assert.deepEqual(listed(resolved, true), ["agent.mock", "agent.mock.native"])
    assert.deepEqual(listed(resolved, false), [])
    assert.deepEqual(listed(unresolved, true), [])
  })

  test("while the world cannot drive agents, a manifest alone leaves every agent capability absent", () => {
    const present = detect(
      fakeEnv(
        {
          "/mock/capabilities/eval.json": JSON.stringify({
            capabilities: ["agent.mock", "provider.fake"],
          }),
        },
        { mockAgents: "/mock" },
      ),
    )
    assert.equal(AGENT_HANDLES, false)
    assert.deepEqual(missing(["agent.mock", "provider.fake"], present), [
      "agent.mock",
      "provider.fake",
    ])
  })

  test("clock warps need a filled sim-clock feature and every crate marked clock-clean", () => {
    const crates = {
      "/repo/crates/nessa-timer/Cargo.toml": '[features]\nsim-clock = ["dep:tokio"]\n',
      "/repo/crates/nessa-server/Cargo.toml": "",
    }
    const marked = (names: readonly string[]): Files =>
      Object.fromEntries(
        names.map((name) => [`/repo/verification/eval/clock-clean/${name}`, ""]),
      )
    const clean = (names: readonly string[], extra: Files = {}) =>
      detect(fakeEnv({ ...crates, ...marked(names), ...extra }))("clock.warp.monotonic")
    assert.equal(clean(["nessa-timer", "nessa-server"]), true)
    assert.equal(clean(["nessa-timer"]), false)
    assert.equal(
      clean(["nessa-timer", "nessa-server"], {
        "/repo/crates/nessa-timer/Cargo.toml": "[features]\nsim-clock = []\n",
      }),
      false,
    )
  })

  test("legacy capabilities need the bridge folder to exist and hold a file", () => {
    const legacy = (files: Files) =>
      missing(
        ["legacy.stress", "legacy.pair", "legacy.chaos", "legacy.checks"],
        detect(fakeEnv(files)),
      )
    assert.deepEqual(legacy({ "/repo/verification/eval/legacy/run.ts": "" }), [])
    assert.equal(
      bridgePresent(
        "/repo",
        () => true,
        () => [],
      ),
      false,
    )
    assert.deepEqual(legacy({}), [
      "legacy.stress",
      "legacy.pair",
      "legacy.chaos",
      "legacy.checks",
    ])
  })

  test("legacy.junit is present once the stress JUnit bridge exists", () => {
    assert.equal(
      detect(fakeEnv({ "/repo/verification/eval/legacy/stress-junit.mjs": "" }))(
        "legacy.junit",
      ),
      true,
    )
    assert.equal(
      detect(fakeEnv({ "/repo/verification/eval/legacy/bridge.mjs": "" }))(
        "legacy.junit",
      ),
      false,
    )
  })
})

describe("a world refuses what it cannot reach", () => {
  const dependencies = {
    processes: systemProcesses(),
    timer: realTimer(),
    capabilities: fakeEnv(),
  }

  test("a missing capability is not reached, by name, before anything starts", async () => {
    await assert.rejects(
      startWorld({ needs: ["clock.real", "agent.modelClient"] }, dependencies),
      (error) => {
        assert.ok(error instanceof NotReachedError)
        assert.deepEqual(error.missing, ["agent.modelClient"])
        return true
      },
    )
  })

  test("agents in the world imply agent.mock", async () => {
    await assert.rejects(
      startWorld(
        { needs: [], agents: { claude: { kind: "claude", native: false } } },
        dependencies,
      ),
      (error) => error instanceof NotReachedError && error.missing.includes("agent.mock"),
    )
  })

  test("a gateway variant implies the world capability it provides", async () => {
    const variant: HarnessVariant = {
      name: "local",
      provides: ["world.local"],
      capabilities: {
        hasPage: false,
        hasSimClock: false,
        needsRoot: false,
        hasPostgres: false,
      },
      prepare: async () => assert.fail("a world that is not reached prepares nothing"),
    }
    await assert.rejects(
      startWorld({ needs: [], gateway: variant }, dependencies),
      (error) =>
        error instanceof NotReachedError && error.missing.join() === "world.local",
    )
  })

  test(
    "negative control: a world that needs only what is present starts and stops clean",
    { skip: worldless },
    async () => {
      const world = await startWorld({ needs: ["clock.real"] }, dependencies)
      assert.deepEqual(await world.stop(), { verdict: "pass", problems: [] })
      await assert.rejects(
        world.clock.warp("monotonic", 1_000),
        (error) => error instanceof NotReachedError,
      )
    },
  )
})
