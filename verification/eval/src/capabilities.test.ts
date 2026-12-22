import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import type { Capability, HarnessVariant } from "./api.ts"
import { NotReachedError, UndeclaredError } from "./api.ts"
import {
  absences,
  agentAbsence,
  deploymentPrepareSkip,
  capabilityNames,
  cargoMetadataRun,
  CLOCK_BOUND,
  detect,
  isCapability,
  linkedWorkspaceCrates,
  missing,
  registry,
  systemCapabilityEnv,
  WIRED_BY_WORLD,
  repoRoot,
  warpClash,
  type CapabilityEnv,
  type Lookup,
} from "./capabilities.ts"
import type { ProcessPort } from "./process.ts"
import { AGENT_HANDLES } from "./agents.ts"
import { bridgePresent, CLOCK_CLEAN, ENGINE_PHASES, FEATURE_PHASES } from "./layout.ts"
import { nativePackages } from "./native-app.ts"
import { systemProcesses } from "./process.ts"
import { realTimer } from "./time.ts"
import { impliedNeeds, startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

type Files = Record<string, string>

function fakeEnv(
  files: Files = {},
  options: {
    gateway?: boolean
    evalGateway?: boolean
    mockAgents?: string
    metadata?: Lookup
    onMetadata?: () => void
    browsers?: readonly string[]
    postgres?: string
    isRoot?: boolean
    realCliEnabled?: boolean
    platform?: NodeJS.Platform
    display?: boolean
    tools?: Readonly<Record<string, string>>
  } = {},
): CapabilityEnv {
  const root = "/repo"
  const has = (path: string) => Object.hasOwn(files, path)
  return {
    repoRoot: root,
    platform: options.platform ?? "linux",
    gatewayBinary: (build = "stress") =>
      build === "eval"
        ? {
            path: "/repo/target/eval-binary/debug/nessa",
            found: options.evalGateway === true,
          }
        : { path: "/repo/target/debug/nessa", found: options.gateway === true },
    exists: (path: string) =>
      has(path) || Object.keys(files).some((file) => file.startsWith(`${path}/`)),
    readText: (path) => (has(path) ? files[path] : undefined),
    listEntries: (path) => [
      ...new Set(
        Object.keys(files)
          .filter((file) => file.startsWith(`${path}/`))
          .map((file) => file.slice(path.length + 1).split("/")[0])
          .filter((name) => name.length > 0),
      ),
    ],
    packageRoot: (name) =>
      name === "@nessalabs/mock-agents" && options.mockAgents !== undefined
        ? { found: options.mockAgents }
        : { error: `Cannot find module '${name}/package.json'` },
    cargoMetadata: () => {
      options.onMetadata?.()
      return options.metadata ?? { error: "no metadata in this test" }
    },
    browserExecutable: (engine) =>
      options.browsers?.includes(engine)
        ? { found: `/browsers/${engine}` }
        : { error: `the Playwright ${engine} browser is not installed` },
    webWindow: () => "/repo/target/eval/web",
    nativeApp: () => "/repo/target/eval/native",
    hasDisplay: () => options.display === true,
    postgresUrl: () => options.postgres,
    isRoot: () => options.isRoot === true,
    realCliEnabled: () => options.realCliEnabled === true,
    tool: (name) => {
      const found = options.tools?.[name]
      return found === undefined ? { error: `${name} is not available` } : { found }
    },
  }
}

type FakePackage = {
  readonly name: string
  readonly deps?: readonly { readonly name: string; readonly kind: string | null }[]
  readonly member?: boolean
}

function metadata(packages: readonly FakePackage[]): { readonly found: string } {
  const id = (name: string) => `path+file:///repo/crates/${name}#0.1.0`
  return {
    found: JSON.stringify({
      packages: packages.map((entry) => ({ id: id(entry.name), name: entry.name })),
      workspace_members: packages
        .filter((entry) => entry.member !== false)
        .map((entry) => id(entry.name)),
      resolve: {
        nodes: packages.map((entry) => ({
          id: id(entry.name),
          deps: (entry.deps ?? []).map((dep) => ({
            pkg: id(dep.name),
            dep_kinds: [{ kind: dep.kind }],
          })),
        })),
      },
    }),
  }
}

describe("capability registry", () => {
  test("names exactly the capabilities of the contract's table", () => {
    const doc = readFileSync(join(repoRoot, "docs/design/eval-suite.md"), "utf8")
    const table = doc.slice(doc.indexOf("## Capabilities"), doc.indexOf("## Clock seam"))
    const phases = [...ENGINE_PHASES, ...FEATURE_PHASES].join("|")
    const named = [
      ...table.matchAll(new RegExp(`^\\| (.+?) \\| (${phases}) \\|`, "gm")),
    ].flatMap((row) =>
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

  test("world.hosted, people.window, and people.many are present exactly when world.local is", () => {
    for (const gateway of [true, false]) {
      const present = detect(fakeEnv({}, { gateway }))
      assert.equal(present("world.hosted"), gateway)
      assert.equal(present("people.window"), gateway)
      assert.equal(present("people.many"), gateway)
    }
  })

  test("world.cells follows world.local; world.sandbox.root requires linux, root, runner, and namespace tools; agent.realCli requires nightly flag and pinned harnesses", () => {
    assert.equal(detect(fakeEnv({}, { gateway: true }))("world.cells"), true)
    assert.equal(detect(fakeEnv({}, { gateway: false }))("world.cells"), false)

    const rootTools = {
      "sandbox-runner": "/repo/target/debug/nessa-sandbox-runner",
      unshare: "/usr/bin/unshare",
      ip: "/usr/sbin/ip",
      nft: "/usr/sbin/nft",
      setpriv: "/usr/bin/setpriv",
    }
    assert.equal(
      detect(fakeEnv({}, { gateway: true, isRoot: false, tools: rootTools }))(
        "world.sandbox.root",
      ),
      false,
    )
    assert.equal(
      detect(
        fakeEnv(
          {},
          { gateway: true, isRoot: true, platform: "darwin", tools: rootTools },
        ),
      )("world.sandbox.root"),
      false,
    )
    assert.equal(
      detect(
        fakeEnv(
          {},
          { gateway: true, isRoot: true, tools: { unshare: "/usr/bin/unshare" } },
        ),
      )("world.sandbox.root"),
      false,
    )
    assert.equal(
      detect(fakeEnv({}, { gateway: true, isRoot: true, tools: rootTools }))(
        "world.sandbox.root",
      ),
      true,
    )

    const harnessFiles = {
      "/repo/crates/nessa-sdk/harnesses/claude-acp/node_modules/.bin/claude-agent-acp":
        "",
      "/repo/crates/nessa-sdk/harnesses/codex-acp/node_modules/.bin/codex-acp": "",
    }
    assert.equal(
      detect(fakeEnv(harnessFiles, { gateway: true, realCliEnabled: false }))(
        "agent.realCli",
      ),
      false,
    )
    assert.equal(
      detect(fakeEnv({}, { gateway: true, realCliEnabled: true }))("agent.realCli"),
      false,
    )
    assert.equal(
      detect(fakeEnv(harnessFiles, { gateway: true, realCliEnabled: true }))(
        "agent.realCli",
      ),
      true,
    )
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
      (["agent.mock", "agent.mock.native", "agent.modelClient"] as const).filter(
        (name) => agentAbsence(name, env, handles) === undefined,
      )
    assert.deepEqual(listed(resolved, true), ["agent.mock", "agent.mock.native"])
    assert.deepEqual(listed(resolved, false), [])
    assert.deepEqual(listed(unresolved, true), [])
    assert.match(
      agentAbsence("agent.mock", unresolved, true) ?? "",
      /could not be found: Cannot find module '@nessalabs\/mock-agents\/package.json'/,
    )
    assert.match(
      agentAbsence("agent.modelClient", resolved, true) ?? "",
      /does not list agent.modelClient/,
    )
    assert.match(agentAbsence("agent.mock", resolved, false) ?? "", /AGENT_HANDLES/)
  })

  test("an absent capability carries why it is absent", () => {
    const why = absences(fakeEnv())
    assert.match(
      why("world.local") ?? "",
      /no gateway binary at \/repo\/target\/debug\/nessa/,
    )
    assert.equal(why("records.read"), why("world.local"))
    assert.match(why("world.pair") ?? "", /no gateway binary/)
    assert.match(why("fault.partition") ?? "", /no gateway binary/)
    assert.equal(why("clock.real"), undefined)
    assert.equal(
      absences({ ...fakeEnv({}, { gateway: true }), platform: "win32" })("world.local"),
      "the world runs on Linux and macOS, not win32",
    )
  })

  test("[EVALWORLD-018|test|postgres-url-makes-them-present] a Postgres URL, the fake KMS, openssl and psql make the deployment worlds present, and a missing piece names itself", () => {
    const gateway = { gateway: true }
    const why = absences(fakeEnv({}, gateway))
    assert.match(why("world.postgres") ?? "", /no Postgres URL/)
    assert.equal(why("world.pair"), why("world.postgres"))
    assert.equal(why("fault.partition"), why("world.postgres"))
    const withUrl = absences(fakeEnv({}, { ...gateway, postgres: "postgres://db/nessa" }))
    assert.match(withUrl("world.pair") ?? "", /fake-kms is not available/)
    const present = detect(
      fakeEnv(
        {},
        {
          ...gateway,
          postgres: "postgres://db/nessa",
          tools: {
            "fake-kms": "/kms",
            openssl: "/usr/bin/openssl",
            psql: "/usr/bin/psql",
          },
        },
      ),
    )
    assert.equal(present("world.postgres"), true)
    assert.equal(present("world.pair"), true)
    assert.equal(present("fault.partition"), true)
    assert.match(
      absences(
        fakeEnv(
          {},
          { ...gateway, postgres: "postgres://db/nessa", tools: { "fake-kms": "/kms" } },
        ),
      )("world.pair") ?? "",
      /openssl is not available/,
    )
    assert.match(
      absences(
        fakeEnv(
          {},
          {
            ...gateway,
            postgres: "postgres://db/nessa",
            tools: { "fake-kms": "/kms", openssl: "/usr/bin/openssl" },
          },
        ),
      )("world.pair") ?? "",
      /psql is not available/,
    )
  })

  test("[EVALWORLD-018|test|prepare-follows-absence] preparing a pair follows the gateway and tool absence, and does not need a Postgres URL to decide", () => {
    assert.match(deploymentPrepareSkip(fakeEnv()) ?? "", /no gateway binary/)
    const gateway = { gateway: true }
    assert.match(
      deploymentPrepareSkip(
        fakeEnv({}, { ...gateway, tools: { openssl: "/usr/bin/openssl" } }),
      ) ?? "",
      /fake-kms is not available/,
    )
    assert.match(
      deploymentPrepareSkip(fakeEnv({}, { ...gateway, tools: { "fake-kms": "/kms" } })) ??
        "",
      /openssl is not available/,
    )
    assert.equal(
      deploymentPrepareSkip(
        fakeEnv(
          {},
          { ...gateway, tools: { "fake-kms": "/kms", openssl: "/usr/bin/openssl" } },
        ),
      ),
      undefined,
    )
  })

  test("a tool lookup asks PATH for that tool's own name", () => {
    const env = systemCapabilityEnv()
    const openssl = env.tool("openssl")
    const missing = env.tool("nessa-eval-no-such-tool" as "openssl")
    assert.equal("found" in openssl, true)
    assert.equal("error" in missing, true)
    if ("error" in missing) assert.match(missing.error, /nessa-eval-no-such-tool/)
  })

  test("a capability the mock-agents manifest lists is present only when the world wires it", async () => {
    const { KNOWN_CAPABILITIES } = await import("@nessalabs/mock-agents")
    const known = [...KNOWN_CAPABILITIES] as Capability[]
    const present = detect(
      fakeEnv(
        {
          "/mock/capabilities/eval.json": JSON.stringify({ capabilities: known }),
        },
        { mockAgents: "/mock", gateway: true },
      ),
    )
    assert.equal(AGENT_HANDLES, true)
    assert.deepEqual(
      [...WIRED_BY_WORLD],
      ["agent.mock", "agent.mock.opencode", "agent.mock.kiro"],
    )
    assert.deepEqual(
      known.filter((name) => present(name)),
      ["agent.mock", "agent.mock.opencode", "agent.mock.kiro"],
    )
    assert.ok(known.includes("provider.fake") && !present("provider.fake"))
    assert.deepEqual(
      missing(["agent.mock", "agent.mock.native", "agent.hold"], present),
      ["agent.mock.native", "agent.hold"],
    )
  })

  test("clock warps need a filled sim-clock feature and every crate the world's binary links marked", () => {
    const filled = {
      "/repo/crates/nessa-timer/Cargo.toml": '[features]\nsim-clock = ["dep:tokio"]\n',
      "/repo/crates/nessa-timer/src/clock/sim.rs": "",
    }
    const graph = metadata([
      {
        name: "nessa-server",
        deps: [
          { name: "nessa-timer", kind: null },
          { name: "nessa-test-kit", kind: "dev" },
        ],
      },
      { name: "nessa-timer", deps: [{ name: "serde", kind: null }] },
      { name: "nessa-test-kit" },
      { name: "nessa-desktop-only" },
      { name: "serde", member: false },
    ])
    const marked = (names: readonly string[]): Files =>
      Object.fromEntries(
        names.map((name) => [`/repo/verification/eval/clock-clean/${name}`, ""]),
      )
    let runs = 0
    const why = (names: readonly string[], extra: Files = {}, found: Lookup = graph) =>
      absences(
        fakeEnv(
          { ...filled, ...marked(names), ...extra },
          {
            metadata: found,
            onMetadata: () => (runs += 1),
            gateway: true,
            evalGateway: true,
          },
        ),
      )
    assert.equal(why(["nessa-timer", "nessa-server"])("clock.warp.monotonic"), undefined)
    assert.match(
      absences(
        fakeEnv(
          { ...filled, ...marked(["nessa-timer", "nessa-server"]) },
          { metadata: graph, gateway: true },
        ),
      )("clock.warp.monotonic") ?? "",
      /^no eval binary at \/repo\/target\/eval-binary\/debug\/nessa/,
    )
    assert.equal(
      why(["nessa-server"])("clock.warp.monotonic"),
      "crates nessa-server links are neither marked in verification/eval/clock-clean nor bound in CLOCK_BOUND: nessa-timer",
    )
    const bound = metadata([
      {
        name: "nessa-server",
        deps: [
          { name: "nessa-timer", kind: null },
          { name: "nessa-postgres", kind: null },
        ],
      },
      { name: "nessa-timer" },
      { name: "nessa-postgres" },
    ])
    assert.equal(
      why(["nessa-timer", "nessa-server"], {}, bound)("clock.warp.monotonic"),
      undefined,
    )
    assert.equal(
      why(["nessa-timer", "nessa-server"], {
        "/repo/crates/nessa-timer/Cargo.toml": "[features]\nruntime = []\n",
      })("clock.warp.monotonic"),
      "nessa-timer has no sim clock (the sim-clock feature and src/clock/sim.rs)",
    )
    assert.equal(
      why(
        [],
        {},
        { error: "cargo metadata exited with 101: no Cargo.toml" },
      )("clock.warp.monotonic"),
      "cargo metadata exited with 101: no Cargo.toml",
    )
    assert.equal(why(["nessa-timer", "nessa-server"])("clock.warp.wall"), undefined)
    assert.deepEqual(linkedWorkspaceCrates("{}"), {
      error: "cargo metadata printed no package graph",
    })
    assert.deepEqual(linkedWorkspaceCrates(graph.found, "nessa-missing"), {
      error: "nessa-missing is not a workspace member",
    })
    runs = 0
    const once = why(["nessa-timer", "nessa-server"])
    once("clock.warp.monotonic")
    once("clock.warp.monotonic")
    assert.equal(runs, 1)
  })

  test("[EVALWORLD-015|test|warp-refused-where-a-bound-crate-runs] a warp is refused only beside a capability that runs a crate whose time it cannot move", () => {
    assert.equal(
      warpClash(["world.local", "agent.mock", "clock.warp.monotonic"]),
      undefined,
    )
    assert.equal(warpClash(["world.sandbox.root", "clock.warp.monotonic"]), undefined)
    assert.equal(warpClash(["world.postgres", "clock.real"]), undefined)
    const sandbox = warpClash(["world.sandbox.root", "clock.warp.wall"])
    assert.deepEqual(sandbox?.warps, ["clock.warp.wall"])
    assert.match(
      sandbox?.reason ?? "",
      /^nessa-sandbox reads .*clock\.warp\.wall cannot move, and world\.sandbox\.root runs it$/,
    )
    assert.equal(
      warpClash(["world.local", "enterprise.authority", "clock.warp.wall"]),
      undefined,
    )
    const ledger = warpClash(["world.postgres", "clock.warp.wall"])
    assert.match(
      ledger?.reason ?? "",
      /nessa-model-egress reads .*clock\.warp\.wall cannot move, and world\.postgres runs it$/,
    )
    const postgres = warpClash(["world.pair", "clock.warp.monotonic"])
    assert.deepEqual(postgres?.warps, ["clock.warp.monotonic"])
    assert.match(
      postgres?.reason ?? "",
      /^nessa-postgres reads .*clock\.warp\.monotonic cannot move, and world\.pair runs it$/,
    )
  })

  test("every crate bound in CLOCK_BOUND is one the time scanner still finds a read in, and none is marked clean", () => {
    const report = JSON.parse(
      execFileSync(
        process.execPath,
        [join(repoRoot, "verification/eval/census/time-sources.mjs"), "--json"],
        {
          encoding: "utf8",
        },
      ),
    ) as {
      readonly clean: readonly string[]
      readonly crates: readonly {
        readonly crate: string
        readonly findings: readonly unknown[]
      }[]
    }
    const dirty = new Set(
      report.crates
        .filter((entry) => entry.findings.length > 0)
        .map((entry) => entry.crate),
    )
    const marked = new Set(readdirSync(join(repoRoot, CLOCK_CLEAN)))
    const stale = Object.keys(CLOCK_BOUND).filter(
      (crate) => !dirty.has(crate) || marked.has(crate),
    )
    assert.deepEqual(stale, [])
    for (const bound of Object.values(CLOCK_BOUND))
      for (const capability of bound.reachedBy)
        assert.ok(isCapability(capability), capability)
  })

  test("cargo metadata runs through the process adapter, and a failure keeps its stderr", () => {
    const calls: string[][] = []
    const port = (status: number, stdout: string, stderr: string): ProcessPort => ({
      spawn: () => assert.fail("metadata does not spawn"),
      openJsonRpc: () => assert.fail("metadata does not open json-rpc"),
      signalGroup: () => false,
      groupMembers: () => [],
      runUntil: async () => ({ status: null, stdout: "", stderr: "" }),
      signal: () => false,
      alive: () => false,
      left: () => [],
      run: (command, args) => {
        calls.push([command, ...args])
        return { status, stdout, stderr }
      },
    })
    assert.deepEqual(cargoMetadataRun(port(0, "{}", ""), "/repo", { PATH: "/bin" }), {
      found: "{}",
    })
    assert.deepEqual(calls[0], [
      "cargo",
      "metadata",
      "--format-version",
      "1",
      "--manifest-path",
      "/repo/Cargo.toml",
    ])
    assert.deepEqual(cargoMetadataRun(port(101, "", "no Cargo.toml\n"), "/repo", {}), {
      error: "cargo metadata exited with 101: no Cargo.toml",
    })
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

  test("agents in the world imply agent.mock, and a kind whose mock is not launched yet implies its own capability", () => {
    assert.deepEqual(
      impliedNeeds({ needs: [], agents: { codex: { kind: "codex", native: false } } }),
      ["agent.mock"],
    )
    assert.deepEqual(
      impliedNeeds({ needs: [], agents: { claude: { kind: "claude", native: true } } }),
      ["agent.mock", "agent.mock.native", "agent.mock.claude"],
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
        (error) => error instanceof UndeclaredError,
      )
    },
  )
})

describe("the built app", () => {
  const packages = Object.fromEntries(
    Object.values(nativePackages("/repo/target/eval/native")).map((path) => [path, ""]),
  )
  const tools = {
    WebKitWebDriver: "/usr/bin/WebKitWebDriver",
    "dbus-daemon": "/usr/bin/dbus-daemon",
    "dpkg-deb": "/usr/bin/dpkg-deb",
  }
  const ready = { gateway: true, platform: "linux", display: true, tools } as const
  const absence = (files: Files, options: Parameters<typeof fakeEnv>[1]) =>
    registry["world.window.native"].absence(fakeEnv(files, options))

  test("is reached with its packages, tools and a display", () => {
    assert.equal(absence(packages, ready), undefined)
  })

  test("says which part is absent", () => {
    const { [nativePackages("/repo/target/eval/native").newer]: _, ...partial } = packages
    assert.match(
      absence(partial, ready) ?? "",
      /newer\.deb \(build it with pnpm eval:native\)/,
    )
    assert.match(absence(packages, { ...ready, display: false }) ?? "", /DISPLAY/)
    assert.match(absence(packages, { ...ready, platform: "darwin" }) ?? "", /Linux only/)
    assert.match(
      absence(packages, { ...ready, gateway: false }) ?? "",
      /no gateway binary/,
    )
    for (const name of Object.keys(tools))
      assert.match(
        absence(packages, {
          ...ready,
          tools: { ...tools, [name]: undefined as never },
        }) ?? "",
        new RegExp(name),
      )
  })
})
