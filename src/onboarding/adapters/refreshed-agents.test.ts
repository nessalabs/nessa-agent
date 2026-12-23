import { describe, expect, it, vi } from "vitest"
import { refreshedAgentReadiness } from "./agents"
import type { AgentReadinessAnswer } from "../application/ports"

const ANSWER: AgentReadinessAnswer = { ok: true, agents: { claude: "ready" } }

describe("refreshing setup's readiness through the session first", () => {
  it("asks agents.runtimeStatus before the unauthenticated read", async () => {
    const order: string[] = []
    const source = {
      read: vi.fn(async () => {
        order.push("route")
        return ANSWER
      }),
    }
    const client = {
      calls: {
        agents: {
          listRuntimes: vi.fn(async () => {
            order.push("runtimeStatus")
            return {}
          }),
        },
      },
    }
    await expect(refreshedAgentReadiness(source, () => client).read()).resolves.toEqual(
      ANSWER,
    )
    expect(order).toEqual(["runtimeStatus", "route"])
  })

  it("reads the route alone when there is no session", async () => {
    const source = { read: vi.fn(async () => ANSWER) }
    await expect(
      refreshedAgentReadiness(source, () => undefined).read(),
    ).resolves.toEqual(ANSWER)
    expect(source.read).toHaveBeenCalledTimes(1)
  })

  it("still reads the route when the refresh fails", async () => {
    const source = { read: vi.fn(async () => ANSWER) }
    const client = {
      calls: { agents: { listRuntimes: () => Promise.reject(new Error("refused")) } },
    }
    await expect(refreshedAgentReadiness(source, () => client).read()).resolves.toEqual(
      ANSWER,
    )
  })

  it("stops waiting on a refresh that never answers", async () => {
    const source = { read: vi.fn(async () => ANSWER) }
    const client = {
      calls: { agents: { listRuntimes: () => new Promise<never>(() => undefined) } },
    }
    let elapse: () => void = () => undefined
    const cancel = vi.fn()
    const reading = refreshedAgentReadiness(
      source,
      () => client,
      (elapsed) => {
        elapse = elapsed
        return cancel
      },
    ).read()
    elapse()
    await expect(reading).resolves.toEqual(ANSWER)
    expect(cancel).toHaveBeenCalled()
  })
})
