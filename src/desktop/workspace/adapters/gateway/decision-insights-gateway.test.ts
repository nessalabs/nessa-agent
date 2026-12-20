import { describe, expect, it, vi } from "vitest"
import { NessaRpcError, type DecisionOverviewResult } from "@nessa/client"
import { DEFAULT_CHANNEL_ID } from "../../model/gateway-id"
import { questionsWaitingIn } from "../../model/waiting-decisions"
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
    expect(localInsights.projects[0]?.projectId).toBe(DEFAULT_CHANNEL_ID)

    unsubscribe()
    expect(wsListeners.size).toBe(0)
  })

  it("translates default and named channel IDs for local workspace overview and waiting counts", async () => {
    const decisionOverview = vi
      .fn()
      .mockResolvedValueOnce(
        makeOverview({
          projects: [
            {
              projectId: "default",
              name: "general",
              totals: {
                decided: 1,
                byYou: 1,
                byHelper: 0,
                against: 0,
                sentBack: 0,
                guessed: 0,
                predicted: 0,
                rules: 0,
              },
              vision: false,
            },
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
      .mockResolvedValueOnce(makeOverview({ projectId: "default" }))
      .mockResolvedValueOnce(makeOverview({ projectId: "payments" }))

    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview,
      },
    }
    const gateway = decisionInsightsGateway({ connected: async () => client })

    const all = await gateway.read(null)
    expect(decisionOverview).toHaveBeenNthCalledWith(1, undefined)
    expect(all.projects.map((project) => project.projectId)).toEqual([
      DEFAULT_CHANNEL_ID,
      "payments",
    ])

    const waiting = [
      { sessionId: "session-1", item: "ask-1", channelId: DEFAULT_CHANNEL_ID },
      { sessionId: "session-2", item: "ask-2", channelId: DEFAULT_CHANNEL_ID },
      { sessionId: "session-3", item: "ask-3", channelId: "payments" },
    ]
    expect(questionsWaitingIn(waiting, all.projects[0]!.projectId)).toBe(2)
    expect(questionsWaitingIn(waiting, all.projects[1]!.projectId)).toBe(1)

    const defaultFiltered = await gateway.read(DEFAULT_CHANNEL_ID)
    expect(decisionOverview).toHaveBeenNthCalledWith(2, "default")
    expect(defaultFiltered.projectId).toBe(DEFAULT_CHANNEL_ID)
    expect(defaultFiltered.projects[0]?.projectId).toBe(DEFAULT_CHANNEL_ID)

    const namedFiltered = await gateway.read("payments")
    expect(decisionOverview).toHaveBeenNthCalledWith(3, "payments")
    expect(namedFiltered.projectId).toBe("payments")
  })

  it("translates default and named channel IDs for remote workspace overview and waiting counts", async () => {
    const orgOverview = vi
      .fn()
      .mockResolvedValueOnce(
        makeOverview({
          projects: [
            {
              projectId: "default",
              name: "general",
              totals: {
                decided: 1,
                byYou: 1,
                byHelper: 0,
                against: 0,
                sentBack: 0,
                guessed: 0,
                predicted: 0,
                rules: 0,
              },
              vision: false,
            },
            {
              projectId: "payments",
              name: "payments",
              totals: {
                decided: 3,
                byYou: 3,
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
      .mockResolvedValueOnce(makeOverview({ projectId: "default" }))
      .mockResolvedValueOnce(makeOverview({ projectId: "payments" }))

    const connected = vi.fn(async (gatewayId: string): Promise<DecisionInsightsClient> => {
      if (gatewayId !== "org-acme") {
        throw new Error(`unexpected gateway ${gatewayId}`)
      }
      return {
        conversation: {
          explainDecision: vi.fn(),
          decisionLog: vi.fn(),
          decisionOverview: orgOverview,
        },
      }
    })
    const gateway = decisionInsightsGateway({
      connected,
      activeWorkspaceId: () => "org-acme",
    })

    const all = await gateway.read(null)
    expect(orgOverview).toHaveBeenNthCalledWith(1, undefined)
    expect(all.projects.map((project) => project.projectId)).toEqual([
      `gw:org-acme:${DEFAULT_CHANNEL_ID}`,
      "gw:org-acme:payments",
    ])

    const waiting = [
      {
        sessionId: "gw:org-acme:session-1",
        item: "ask-1",
        channelId: `gw:org-acme:${DEFAULT_CHANNEL_ID}`,
      },
      {
        sessionId: "gw:org-acme:session-2",
        item: "ask-2",
        channelId: "gw:org-acme:payments",
      },
    ]
    expect(questionsWaitingIn(waiting, all.projects[0]!.projectId)).toBe(1)
    expect(questionsWaitingIn(waiting, all.projects[1]!.projectId)).toBe(1)

    const defaultFiltered = await gateway.read(`gw:org-acme:${DEFAULT_CHANNEL_ID}`)
    expect(connected).toHaveBeenLastCalledWith("org-acme")
    expect(orgOverview).toHaveBeenNthCalledWith(2, "default")
    expect(defaultFiltered.projectId).toBe(`gw:org-acme:${DEFAULT_CHANNEL_ID}`)
    expect(defaultFiltered.projects[0]?.projectId).toBe(`gw:org-acme:${DEFAULT_CHANNEL_ID}`)

    const namedFiltered = await gateway.read("gw:org-acme:payments")
    expect(connected).toHaveBeenLastCalledWith("org-acme")
    expect(orgOverview).toHaveBeenNthCalledWith(3, "payments")
    expect(namedFiltered.projectId).toBe("gw:org-acme:payments")
  })
})
