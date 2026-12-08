import { bounds } from "../generated/product.js"
import { describe, expect, it, vi } from "vitest"
import { createAgentsApi } from "./agents-api.js"

const offered = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [],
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
  it("reads and validates the gateway catalog", async () => {
    const request = vi.fn().mockResolvedValue(offered)
    const api = createAgentsApi({ request })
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
    const api = createAgentsApi({ request: vi.fn().mockResolvedValue(invalid) })
    await expect(api.list()).rejects.toThrow()
  })
})

it("requests pinned installation with an explicit invocation and long download timeout", async () => {
  const result = {
    agent: "claude",
    version: "1.0",
    downloaded: true,
    cleanupPending: false,
  }
  const request = vi.fn().mockResolvedValue(result)
  const api = createAgentsApi({ request })
  expect(await api.install("claude", "invocation")).toEqual(result)
  expect(request).toHaveBeenCalledWith(
    "agents.install",
    { agent: "claude", requestId: "invocation" },
    { atLeastMs: 46 * 60 * 1000 },
  )
})

it.each([
  { agent: "unknown", version: "1", archiveBytes: 10, installed: false },
  { agent: "claude", version: "1", archiveBytes: -1, installed: false },
  { agent: "claude", version: "1", archiveBytes: 10, installed: "yes" },
])("rejects invalid download offers before display", async (offer) => {
  const api = createAgentsApi({ request: vi.fn().mockResolvedValue({ agents: [offer] }) })
  await expect(api.installOptions()).rejects.toThrow()
})

it("uses the published UTF-8 version bound for offers and results", async () => {
  const version = "é".repeat(bounds.maxAgentInstallVersionBytes / 2)
  const offer = { agent: "claude", version, archiveBytes: 1, installed: true }
  const result = { agent: "claude", version, downloaded: false, cleanupPending: false }
  const request = vi.fn().mockResolvedValue({ agents: [offer] })
  const api = createAgentsApi({ request })
  expect(await api.installOptions()).toEqual({ agents: [offer] })
  request.mockResolvedValue(result)
  expect(await api.install("claude", "bounded")).toEqual(result)
  request.mockResolvedValue({ ...result, version: version + "é" })
  await expect(api.install("claude", "oversized")).rejects.toThrow()
  request.mockResolvedValue({ agents: [{ ...offer, version: version + "é" }] })
  await expect(api.installOptions()).rejects.toThrow()
})

it("enforces the schema-owned configured-agent count for unique valid rows", async () => {
  const agents = Array.from({ length: bounds.maxConfiguredAgents }, (_, index) => ({
    ...offered.agents[0],
    agent: `agent-${index}`,
  }))
  const api = createAgentsApi({
    request: vi.fn().mockResolvedValue({
      agents,
      defaultAgent: "agent-0",
      nativeHooks: offered.nativeHooks,
      launchSources: offered.launchSources,
    }),
  })
  expect((await api.list()).agents).toHaveLength(bounds.maxConfiguredAgents)
  agents.push({ ...offered.agents[0], agent: "one-too-many" })
  await expect(api.list()).rejects.toThrow("Invalid agents.list answer")
})

it("rejects invalid invocation IDs before dispatch and preserves bounded IDs", async () => {
  const limit = bounds.maxAgentInstallRequestIdBytes
  const result = {
    agent: "claude",
    version: "1",
    downloaded: true,
    cleanupPending: false,
  }
  const request = vi.fn().mockResolvedValue(result)
  const api = createAgentsApi({ request })
  for (const requestId of [
    "",
    "x".repeat(limit + 1),
    "é".repeat(Math.floor(limit / 2)) + "x",
    "x".repeat(4097),
    "\uD800",
    "\uDC00",
  ]) {
    await expect(api.install("claude", requestId)).rejects.toThrow(
      "Invalid agent installation request ID",
    )
  }
  expect(request).not.toHaveBeenCalled()
  for (const requestId of [
    "x".repeat(limit),
    "é".repeat(Math.floor(limit / 2)),
    "\0".repeat(limit),
    "\u007f".repeat(limit),
    "\u0085".repeat(Math.floor(limit / 2)),
    "\\".repeat(limit),
    "\uD83D\uDCA9",
  ]) {
    expect(await api.install("claude", requestId)).toEqual(result)
    expect(request).toHaveBeenLastCalledWith(
      "agents.install",
      { agent: "claude", requestId },
      { atLeastMs: 46 * 60 * 1000 },
    )
  }
})

it("sends a native-hooks choice and reads the choice now in effect", async () => {
  const result = { requestId: "turn", agent: "claude", enabled: true }
  const request = vi.fn().mockResolvedValue(result)
  const api = createAgentsApi({ request })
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
  const api = createAgentsApi({ request })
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
  const api = createAgentsApi({ request })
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
  const api = createAgentsApi({ request })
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
  const api = createAgentsApi({ request })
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
})

it("asks the gateway to restart onto its stored launch sources and reads whether it will", async () => {
  const request = vi.fn().mockResolvedValue({ restarting: true })
  const api = createAgentsApi({ request })
  expect(await api.applyLaunchSources("attempt")).toEqual({ restarting: true })
  expect(request).toHaveBeenCalledWith("agents.applyLaunchSources", {
    requestId: "attempt",
  })
  request.mockResolvedValue({})
  await expect(api.applyLaunchSources("attempt")).rejects.toThrow()
})
