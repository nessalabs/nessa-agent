import { bounds } from "../generated/product.js"
import { describe, expect, it, vi } from "vitest"
import { ConnectionFollows } from "../application/connection-follows.js"
import { FakeConnection } from "../ports/testing/fake-connection.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import type { RpcRequester } from "../ports/session-port.js"
import { createAgentsApi } from "./agents-api.js"

function followed() {
  const connection = new FakeConnection()
  const follower = new ConnectionFollows({
    connection,
    clock: new ManualClock(),
    chance: () => 1,
    rules: {},
    sharedRefusals: [],
    answerWithinMs: 1,
    words: { changed: "changed", ended: "ended", stop: "stop" },
    readChanged: (payload) => payload as never,
    readEnded: (payload) => payload as never,
  })
  return { connection, follower }
}

const agentsApi = (port: RpcRequester) => createAgentsApi(port, followed().follower)

const offered = {
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [],
  runtimes: [],
  agents: [
    {
      agent: "claude",
      launchSource: "default",
      defaultModel: "claude-sonnet-5",
      models: [
        {
          modelId: "claude-sonnet-5",
          displayName: "Claude Sonnet 5",
          maxContextWindowTokens: 200000,
          reasoning: true,
          imageInput: true,
          effortLevels: [],
          fastMode: false,
          approvalModes: [
            {
              id: "ask",
              name: "Provider asks",
              description: "The provider requests approval where required.",
            },
          ],
        },
      ],
    },
  ],
}

describe("authenticated agent choices", () => {
  it("[FOLLOW-022|test|read-as-they-are-listed] follows the agents as they are listed, and throws ones it cannot read", async () => {
    const { connection, follower } = followed()
    const agents = createAgentsApi({ request: vi.fn() }, follower).follow()
    const tell = (change: unknown) =>
      connection.say("changed", { followId: "f1", whole: true, change })
    const first = agents.next()
    expect(connection.sends).toMatchObject([
      { method: "agents.follow", params: { followId: "f1" } },
    ])
    tell(offered)
    expect((await first).value).toEqual({ start: true, changes: [offered] })
    const second = agents.next()
    tell({ ...offered, defaultAgent: "nobody" })
    await expect(second).rejects.toThrow("Default agent is not configured")
    const strange = createAgentsApi({ request: vi.fn() }, follower).follow().next()
    connection.say("changed", { followId: "f2", change: { ...offered, more: 1 } })
    await expect(strange).rejects.toThrow("unexpected more")
  })

  it("reads and validates the gateway catalog", async () => {
    const request = vi.fn().mockResolvedValue(offered)
    const api = agentsApi({ request })
    expect(await api.list()).toEqual(offered)
    expect(request).toHaveBeenCalledWith("agents.list", {})
  })

  it.each([
    { ...offered, agents: [{ ...offered.agents[0], defaultModel: "absent" }] },
    {
      ...offered,
      agents: [
        {
          ...offered.agents[0],
          models: [{ ...offered.agents[0].models[0], approvalModes: [] }],
        },
      ],
    },
    { ...offered, agents: [...offered.agents, offered.agents[0]] },
    // A field an older gateway sent that this build no longer reads.
    { ...offered, environments: [] },
    { ...offered, commandHosts: [] },
  ])("rejects contradictory catalog facts before display", async (invalid) => {
    const api = agentsApi({ request: vi.fn().mockResolvedValue(invalid) })
    await expect(api.list()).rejects.toThrow()
  })
})

const ready = {
  agent: "claude",
  state: "ready",
  provisional: false,
  pinned: false,
  path: "/usr/local/bin/claude",
  version: "2.1.257",
  generation: 3,
}

it("reads runtime statuses with the snapshot and gateway process they came from", async () => {
  const answer = { agents: [ready], snapshotId: 2, gatewayEpoch: offered.gatewayEpoch }
  const request = vi.fn().mockResolvedValue(answer)
  const api = agentsApi({ request })
  expect(await api.runtimeStatus()).toEqual(answer)
  expect(request).toHaveBeenCalledWith("agents.runtimeStatus", {})
})

it.each([
  { agents: [ready], snapshotId: 0, gatewayEpoch: offered.gatewayEpoch },
  { agents: [ready], snapshotId: 1, gatewayEpoch: "not-an-epoch" },
  { agents: [ready, ready], snapshotId: 1, gatewayEpoch: offered.gatewayEpoch },
  {
    agents: [{ ...ready, state: "installing" }],
    snapshotId: 1,
    gatewayEpoch: offered.gatewayEpoch,
  },
  {
    agents: [{ ...ready, invalidReason: "not_executable" }],
    snapshotId: 1,
    gatewayEpoch: offered.gatewayEpoch,
  },
  {
    agents: [{ ...ready, generation: -1 }],
    snapshotId: 1,
    gatewayEpoch: offered.gatewayEpoch,
  },
])("rejects a runtime status answer that contradicts itself", async (invalid) => {
  const api = agentsApi({ request: vi.fn().mockResolvedValue(invalid) })
  await expect(api.runtimeStatus()).rejects.toThrow()
})

it("sends a Re-check for one agent or all, and reads the generations it started", async () => {
  const answer = {
    generations: [{ agent: "claude", generation: 4 }],
    gatewayEpoch: offered.gatewayEpoch,
  }
  const request = vi.fn().mockResolvedValue(answer)
  const api = agentsApi({ request })
  expect(await api.recheckRuntimes("again", "claude")).toEqual(answer)
  expect(request).toHaveBeenLastCalledWith("agents.recheckRuntimes", {
    agent: "claude",
    requestId: "again",
  })
  await api.recheckRuntimes("every")
  expect(request).toHaveBeenLastCalledWith("agents.recheckRuntimes", {
    requestId: "every",
  })
})

it("pins or clears an executable path and checks the answer names the same agent", async () => {
  const answer = {
    status: { ...ready, pinned: true },
    snapshotId: 2,
    gatewayEpoch: offered.gatewayEpoch,
  }
  const request = vi.fn().mockResolvedValue(answer)
  const api = agentsApi({ request })
  expect(await api.setExecutablePath("claude", "/opt/claude", "pin")).toEqual(answer)
  expect(request).toHaveBeenLastCalledWith("agents.setExecutablePath", {
    agent: "claude",
    path: "/opt/claude",
    requestId: "pin",
  })
  await api.setExecutablePath("claude", null, "clear")
  expect(request).toHaveBeenLastCalledWith("agents.setExecutablePath", {
    agent: "claude",
    path: null,
    requestId: "clear",
  })
  await expect(api.setExecutablePath("codex", null, "other")).rejects.toThrow()
})

it("rejects invalid runtime request IDs and paths before dispatch", async () => {
  const request = vi.fn()
  const api = agentsApi({ request })
  for (const requestId of ["", "x".repeat(bounds.maxRuntimeRequestIdBytes + 1), "\uD800"])
    await expect(api.recheckRuntimes(requestId)).rejects.toThrow(
      "Invalid runtime request ID",
    )
  for (const path of [
    "",
    "/" + "x".repeat(bounds.maxExecutablePathBytes),
    "/\uDC00",
    "codex",
    "./codex",
    "/usr/bin/a\0b",
  ])
    await expect(api.setExecutablePath("claude", path, "pin")).rejects.toThrow(
      "Invalid executable path",
    )
  expect(request).not.toHaveBeenCalled()
})

it("enforces the schema-owned configured-agent count for unique valid rows", async () => {
  const agents = Array.from({ length: bounds.maxConfiguredAgents }, (_, index) => ({
    ...offered.agents[0],
    agent: `agent-${index}`,
  }))
  const api = agentsApi({
    request: vi.fn().mockResolvedValue({
      agents,
      defaultAgent: "agent-0",
      nativeHooks: offered.nativeHooks,
      launchSources: offered.launchSources,
      runtimes: offered.runtimes,
      catalog: offered.catalog,
      snapshotId: offered.snapshotId,
      gatewayEpoch: offered.gatewayEpoch,
    }),
  })
  expect((await api.list()).agents).toHaveLength(bounds.maxConfiguredAgents)
  agents.push({ ...offered.agents[0], agent: "one-too-many" })
  await expect(api.list()).rejects.toThrow("Invalid agents.list answer")
})

it("sends a native-hooks choice and reads the choice now in effect", async () => {
  const result = { requestId: "turn", agent: "claude", enabled: true }
  const request = vi.fn().mockResolvedValue(result)
  const api = agentsApi({ request })
  expect(await api.setNativeHooks("claude", true, "turn")).toEqual(result)
  expect(request).toHaveBeenCalledWith("agents.setNativeHooks", {
    agent: "claude",
    enabled: true,
    requestId: "turn",
  })
})

it("rejects an unknown harness and a hooks copy on an agent row before display", async () => {
  const request = vi
    .fn()
    .mockResolvedValue({ requestId: "turn", agent: "opencode", enabled: true })
  const api = agentsApi({ request })
  await expect(api.setNativeHooks("claude", true, "turn")).rejects.toThrow(
    "Invalid agents.setNativeHooks answer",
  )
  // The catalog-level choice is the only copy: a row repeating it could disagree.
  request.mockResolvedValue({
    ...offered,
    agents: [{ ...offered.agents[0], nativeHooks: "on" }],
  })
  await expect(api.list()).rejects.toThrow()
})

it("rejects a hooks result that answers another request or harness", async () => {
  const request = vi
    .fn()
    .mockResolvedValue({ requestId: "other", agent: "claude", enabled: true })
  const api = agentsApi({ request })
  await expect(api.setNativeHooks("claude", true, "turn")).rejects.toThrow(
    "Native hooks result answers a different command",
  )
  request.mockResolvedValue({ requestId: "turn", agent: "codex", enabled: true })
  await expect(api.setNativeHooks("claude", true, "turn")).rejects.toThrow(
    "Native hooks result answers a different command",
  )
})

it("sends a launch source choice and reads whether it moved", async () => {
  const request = vi.fn().mockResolvedValue({ applied: true })
  const api = agentsApi({ request })
  expect(await api.setLaunchSource("claude", "mock", "attempt")).toEqual({
    applied: true,
  })
  expect(request).toHaveBeenCalledWith("agents.setLaunchSource", {
    agent: "claude",
    source: "mock",
    requestId: "attempt",
  })
  request.mockResolvedValue({ applied: "yes" })
  await expect(api.setLaunchSource("claude", "mock", "attempt")).rejects.toThrow()
  await expect(api.setLaunchSource("claude", "mock", "")).rejects.toThrow()
})

it("rejects a catalog with an unknown started source or a repeated stored choice", async () => {
  const request = vi.fn()
  const api = agentsApi({ request })
  request.mockResolvedValue({
    ...offered,
    agents: [{ ...offered.agents[0], launchSource: "elsewhere" }],
  })
  await expect(api.list()).rejects.toThrow()
  request.mockResolvedValue({
    ...offered,
    launchSources: [
      { agent: "claude", source: "mock" },
      { agent: "claude", source: "default" },
    ],
  })
  await expect(api.list()).rejects.toThrow()
  request.mockResolvedValue({
    ...offered,
    agents: [{ ...offered.agents[0], launchSource: "mockMissing" }],
    launchSources: [{ agent: "claude", source: "mock" }],
  })
  await expect(api.list()).resolves.toMatchObject({
    launchSources: [{ agent: "claude", source: "mock" }],
  })
  const ready = {
    agent: "claude",
    state: "ready",
    provisional: false,
    pinned: true,
    path: "/opt/claude",
    generation: 4,
  }
  request.mockResolvedValue({ ...offered, runtimes: [ready] })
  await expect(api.list()).resolves.toMatchObject({ runtimes: [ready] })
  for (const runtimes of [undefined, [ready, ready], [{ ...ready, state: "shadowed" }]]) {
    request.mockResolvedValue({ ...offered, runtimes })
    await expect(api.list()).rejects.toThrow()
  }
})

it("asks the gateway to restart onto its stored launch sources and reads whether it will", async () => {
  const request = vi.fn().mockResolvedValue({ restarting: true })
  const api = agentsApi({ request })
  expect(await api.applyLaunchSources("attempt")).toEqual({ restarting: true })
  expect(request).toHaveBeenCalledWith("agents.applyLaunchSources", {
    requestId: "attempt",
  })
  request.mockResolvedValue({})
  await expect(api.applyLaunchSources("attempt")).rejects.toThrow()
})
