import { describe, expect, it } from "vitest"
import { type AgentsListResult, type ConnectionState } from "@nessa/client/internal"
import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import {
  launchSourcesGateway,
  waitsForRestart,
  type LaunchSourcesClient,
} from "./launch-sources-gateway"

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  const client: LaunchSourcesClient = {
    ...calls,
    onConnectionStateChange: () => () => {},
  }
  return { gateway: launchSourcesGateway({ connected: async () => client }), asked }
}

const model = {
  modelId: "m",
  displayName: "M",
  maxContextWindowTokens: 1,
  reasoning: false,
  imageInput: false,
  effortLevels: [],
  startLevels: [],
  fastMode: false,
  approvalModes: [{ id: "ask" as const, name: "Ask", description: "Asks first" }],
}

const catalog: AgentsListResult = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  launchSources: [
    { agent: "claude", source: "mock" },
    { agent: "codex", source: "default" },
    { agent: "kiro", source: "mock" },
  ],
  runtimes: [],
  items: [
    { agent: "claude", defaultModel: "m", models: [model], launchSource: "default" },
    { agent: "codex", defaultModel: "m", models: [model], launchSource: "default" },
  ],
}

describe("launchSourcesGateway", () => {
  it("puts each stored choice beside what this run started from", async () => {
    const { gateway } = over({ "agents.list": () => catalog })
    const read = await gateway.read()
    expect(read).toMatchObject({
      ok: true,
      rows: [
        { agent: "claude", stored: "mock", started: "default" },
        { agent: "codex", stored: "default", started: "default" },
        { agent: "kiro", stored: "mock", started: undefined },
      ],
    })
    if (!read.ok) throw new Error("unread")
    expect(read.rows.map(waitsForRestart)).toEqual([true, false, false])
  })

  it("counts a missing mock as started on the mock, so no restart is owed", () => {
    expect(
      waitsForRestart({
        agent: "claude",
        name: "Claude",
        stored: "mock",
        started: "mockMissing",
      }),
    ).toBe(false)
    expect(
      waitsForRestart({
        agent: "claude",
        name: "Claude",
        stored: "default",
        started: "mockMissing",
      }),
    ).toBe(true)
  })

  it("sends the attempt's id and says a refusal without a choice", async () => {
    let refuse = false
    const { gateway, asked } = over({
      "agents.list": () => {
        throw refusing("internal_error")
      },
      "agents.setLaunchSource": () => {
        if (refuse) throw refusing("invalid_request")
        return { applied: true }
      },
      "agents.applyLaunchSources": () => {
        if (refuse) throw refusing("gateway_cannot_restart")
        return { restarting: true }
      },
    })
    await expect(gateway.read()).resolves.toEqual({ ok: false })
    await expect(gateway.set("codex", "mock", "attempt")).resolves.toEqual({
      ok: true,
      applied: true,
    })
    await expect(gateway.apply("restart")).resolves.toEqual({
      ok: true,
      restarting: true,
    })
    refuse = true
    await expect(gateway.set("codex", "default", "again")).resolves.toEqual({ ok: false })
    await expect(gateway.apply("down")).resolves.toEqual({ ok: false })
    expect(asked.slice(1).map(({ params }) => params)).toEqual([
      { agent: "codex", source: "mock", requestId: "attempt" },
      { requestId: "restart" },
      { agent: "codex", source: "default", requestId: "again" },
      { requestId: "down" },
    ])
  })

  it("tells listeners each time the connection it used comes back", async () => {
    const handlers: ((state: ConnectionState) => void)[] = []
    const used: LaunchSourcesClient = {
      ...answeringClient({ "agents.list": () => catalog }).calls,
      onConnectionStateChange: (handler) => {
        handlers.push(handler)
        return () => handlers.splice(handlers.indexOf(handler), 1)
      },
    }
    const gateway = launchSourcesGateway({ connected: () => Promise.resolve(used) })
    let heard = 0
    const stop = gateway.onReconnected(() => {
      heard += 1
    })
    await gateway.read()
    await gateway.read()
    expect(handlers).toHaveLength(1)
    handlers[0]?.({ status: "reconnecting" } as ConnectionState)
    expect(heard).toBe(0)
    handlers[0]?.({ status: "connected" } as ConnectionState)
    expect(heard).toBe(1)
    stop()
    handlers[0]?.({ status: "connected" } as ConnectionState)
    expect(heard).toBe(1)
  })
})
