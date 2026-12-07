import { describe, expect, it } from "vitest"
import type { AgentsApi, AgentsListResult } from "@nessa/client"
import {
  launchSourcesGateway,
  waitsForRestart,
  type LaunchSourcesClient,
} from "./launch-sources-gateway"

function client(
  agents: Pick<AgentsApi, "list" | "setLaunchSource" | "applyLaunchSources">,
): LaunchSourcesClient {
  return { agents }
}

const catalog: AgentsListResult = {
  nativeHooks: { claude: "off", codex: "off" },
  launchSources: [
    { agent: "claude", source: "mock" },
    { agent: "codex", source: "default" },
    { agent: "kiro", source: "mock" },
  ],
  agents: [
    { agent: "claude", defaultModel: "m", models: [], launchSource: "default" },
    { agent: "codex", defaultModel: "m", models: [], launchSource: "default" },
  ],
}

describe("launchSourcesGateway", () => {
  it("puts each stored choice beside what this run started from", async () => {
    const gateway = launchSourcesGateway({
      connected: () =>
        Promise.resolve(
          client({
            list: () => Promise.resolve(catalog),
            setLaunchSource: () => Promise.reject(new Error("unused")),
            applyLaunchSources: () => Promise.reject(new Error("unused")),
          }),
        ),
    })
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
    const sent: unknown[] = []
    let refuse = false
    const gateway = launchSourcesGateway({
      connected: () =>
        Promise.resolve(
          client({
            list: () => Promise.reject(new Error("down")),
            setLaunchSource: (agent, source, requestId) => {
              sent.push({ agent, source, requestId })
              return refuse
                ? Promise.reject(new Error("invalid_request"))
                : Promise.resolve({ applied: true })
            },
            applyLaunchSources: (requestId) =>
              requestId === "down"
                ? Promise.reject(new Error("unsupported"))
                : Promise.resolve({ restarting: true }),
          }),
        ),
    })
    await expect(gateway.read()).resolves.toEqual({ ok: false })
    await expect(gateway.set("codex", "mock", "attempt")).resolves.toEqual({
      ok: true,
      applied: true,
    })
    refuse = true
    await expect(gateway.set("codex", "default", "again")).resolves.toEqual({ ok: false })
    await expect(gateway.apply("restart")).resolves.toEqual({
      ok: true,
      restarting: true,
    })
    await expect(gateway.apply("down")).resolves.toEqual({ ok: false })
    expect(sent).toEqual([
      { agent: "codex", source: "mock", requestId: "attempt" },
      { agent: "codex", source: "default", requestId: "again" },
    ])
  })
})
