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
})
