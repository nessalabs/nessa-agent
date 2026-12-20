import { describe, expect, it, vi } from "vitest"
import { NessaRpcError, type DecisionOverviewResult } from "@nessa/client"
import {
  decisionInsightsGateway,
  type DecisionInsightsClient,
} from "./decision-insights-gateway"

function makeOverview(
  overrides: Partial<DecisionOverviewResult> = {},
): DecisionOverviewResult {
  return {
    days: [{ dayMs: 1_700_000_000_000, byYou: 1, byHelper: 0 }],
    totals: {
      decided: 1,
      byYou: 1,
      byHelper: 0,
      against: 1,
      sentBack: 0,
      guessed: 0,
      predicted: 0,
      rules: 0,
    },
    projects: [
      {
        projectId: "default",
        name: "general",
        totals: {
          decided: 1,
          byYou: 1,
          byHelper: 0,
          against: 1,
          sentBack: 0,
          guessed: 0,
          predicted: 0,
          rules: 0,
        },
        vision: false,
      },
    ],
    recent: [
      {
        askId: "a".repeat(32),
        question: "Ship Friday?",
        answer: "Monday instead",
        by: "you",
        against: true,
        taught: "Said “Nobody watches Friday releases”",
      },
    ],
    truncated: false,
    ...overrides,
  }
}

describe("decisionInsightsGateway", () => {
  it("reads decision.overview and exposes askWhy default", async () => {
    const decisionOverview = vi.fn().mockResolvedValue(makeOverview())
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview,
      },
    }
    const gateway = decisionInsightsGateway({ connected: async () => client })
    const insights = await gateway.read(null)
    expect(decisionOverview).toHaveBeenCalledWith(undefined)
    expect(insights.projectId).toBeNull()
    expect(insights.totals.decided).toBe(1)
    expect(insights.totals.against).toBe(1)
    expect(insights.helper.defaults.askWhy).toBe(true)
    expect(insights.helper.defaults.ruleQuestions).toBe(false)
    expect(insights.recent[0]?.taught).toBe("Said “Nobody watches Friday releases”")
  })

  it("maps explainDecision results and notifies subscribers on save", async () => {
    const explainDecision = vi
      .fn()
      .mockResolvedValueOnce({
        askId: "a".repeat(32),
        reason: "Keep Fridays quiet",
        explainedAtMs: 2_000,
      })
      .mockRejectedValueOnce(new NessaRpcError("explain_window_expired", "expired"))
      .mockRejectedValueOnce(new NessaRpcError("ask_not_settled", "not settled"))
      .mockRejectedValueOnce(new Error("network down"))
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision,
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const gateway = decisionInsightsGateway({ connected: async () => client })
    const notified = vi.fn()
    gateway.subscribe(notified)

    await expect(
      gateway.explain(
        "00000000-0000-4000-8000-000000000001",
        "a".repeat(32),
        "Keep Fridays quiet",
      ),
    ).resolves.toBe("saved")
    expect(notified).toHaveBeenCalledTimes(1)

    await expect(
      gateway.explain("00000000-0000-4000-8000-000000000001", "a".repeat(32), "Late"),
    ).resolves.toBe("late")
    await expect(
      gateway.explain(
        "00000000-0000-4000-8000-000000000001",
        "a".repeat(32),
        "Unsettled",
      ),
    ).resolves.toBe("refused")
    await expect(
      gateway.explain("00000000-0000-4000-8000-000000000001", "a".repeat(32), "Offline"),
    ).resolves.toBe("unavailable")
    expect(notified).toHaveBeenCalledTimes(1)
  })

  it("routes all-projects overview to the active workspace and notifies on workspace change", async () => {
    const localOverview = vi.fn().mockResolvedValue(makeOverview())
    const orgOverview = vi.fn().mockResolvedValue(
      makeOverview({
        projects: [
          {
            projectId: "payments",
            name: "payments",
            totals: {
              decided: 2,
              byYou: 2,
              byHelper: 0,
              against: 0,
              sentBack: 0,
              guessed: 0,
              predicted: 0,
              rules: 0,
            },
            vision: false,
          },
        ],
      }),
    )
    const clients: Record<string, DecisionInsightsClient> = {
      local: {
        conversation: {
          explainDecision: vi.fn(),
          decisionLog: vi.fn(),
          decisionOverview: localOverview,
        },
      },
      "org-acme": {
        conversation: {
          explainDecision: vi.fn(),
          decisionLog: vi.fn(),
          decisionOverview: orgOverview,
        },
      },
    }
    let active = "org-acme"
    const wsListeners = new Set<() => void>()
    const gateway = decisionInsightsGateway({
      connected: async (gatewayId) => clients[gatewayId]!,
      activeWorkspaceId: () => active,
      subscribeWorkspace: (listener) => {
        wsListeners.add(listener)
        return () => wsListeners.delete(listener)
      },
    })

    const notified = vi.fn()
    const unsubscribe = gateway.subscribe(notified)
    expect(wsListeners.size).toBe(1)

    const orgInsights = await gateway.read(null)
    expect(orgOverview).toHaveBeenCalledWith(undefined)
    expect(localOverview).not.toHaveBeenCalled()
    expect(orgInsights.projects[0]?.projectId).toBe("gw:org-acme:payments")

    wsListeners.forEach((listener) => listener())
    expect(notified).toHaveBeenCalledTimes(0)

    active = "local"
    wsListeners.forEach((listener) => listener())
    expect(notified).toHaveBeenCalledTimes(1)

    const localInsights = await gateway.read(null)
    expect(localOverview).toHaveBeenCalledWith(undefined)
    expect(localInsights.projects[0]?.projectId).toBe("default")

    unsubscribe()
    expect(wsListeners.size).toBe(0)
  })
})
