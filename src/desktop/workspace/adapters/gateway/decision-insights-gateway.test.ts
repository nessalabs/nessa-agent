import { describe, expect, it, vi } from "vitest"
import { NessaRpcError, type DecisionOverviewResult } from "@nessa/client"
import type { WorkspaceUpdate } from "../../application/ports"
import { DEFAULT_CHANNEL_ID } from "../../model/gateway-id"
import { questionsWaitingIn } from "../../model/waiting-decisions"
import type { SessionSummary } from "../../model/workspace-index"
import {
  decisionInsightsGateway,
  type DecisionInsightsClient,
} from "./decision-insights-gateway"

function makeSession(overrides: Partial<SessionSummary> = {}): SessionSummary {
  return {
    id: "00000000-0000-4000-8000-000000000001",
    channelId: DEFAULT_CHANNEL_ID,
    gatewayId: "local",
    title: "Release check",
    model: { provider: "anthropic", modelId: "claude-sonnet-4" },
    status: "idle",
    startedAt: 1_000,
    updatedAt: 2_000,
    preview: "Done",
    pinned: false,
    unread: false,
    revision: 1,
    ...overrides,
  }
}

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

    const connected = vi.fn(
      async (gatewayId: string): Promise<DecisionInsightsClient> => {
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
      },
    )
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
    expect(defaultFiltered.projects[0]?.projectId).toBe(
      `gw:org-acme:${DEFAULT_CHANNEL_ID}`,
    )

    const namedFiltered = await gateway.read("gw:org-acme:payments")
    expect(connected).toHaveBeenLastCalledWith("org-acme")
    expect(orgOverview).toHaveBeenNthCalledWith(3, "payments")
    expect(namedFiltered.projectId).toBe("gw:org-acme:payments")
  })

  it("subscribes to workspace changes only while listeners exist and cleans up on last unsubscribe", () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const subscribeChanges = vi.fn((listener: (update: WorkspaceUpdate) => void) => {
      changeListeners.add(listener)
      return () => {
        changeListeners.delete(listener)
      }
    })
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      subscribeChanges,
    })

    expect(subscribeChanges).not.toHaveBeenCalled()
    expect(changeListeners.size).toBe(0)

    const first = vi.fn()
    const second = vi.fn()
    const unsubFirst = gateway.subscribe(first)
    expect(subscribeChanges).toHaveBeenCalledTimes(1)
    expect(changeListeners.size).toBe(1)

    const unsubSecond = gateway.subscribe(second)
    expect(subscribeChanges).toHaveBeenCalledTimes(1)
    expect(changeListeners.size).toBe(1)

    unsubFirst()
    expect(changeListeners.size).toBe(1)

    unsubSecond()
    expect(changeListeners.size).toBe(0)

    const third = vi.fn()
    const unsubThird = gateway.subscribe(third)
    expect(subscribeChanges).toHaveBeenCalledTimes(2)
    expect(changeListeners.size).toBe(1)
    unsubThird()
    expect(changeListeners.size).toBe(0)
  })

  it("invalidates on auto-pick, remote settlement, remote explain, session removal, and resync while ignoring non-decision noise", async () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emit = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      activeWorkspaceId: () => "local",
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const notified = vi.fn()
    const unsubscribe = gateway.subscribe(notified)

    emit({
      kind: "catalog",
      gatewayId: "local",
      catalog: { gatewayEpoch: "epoch", snapshotId: 1, agents: [] },
    })
    emit({
      kind: "runtimes",
      gatewayId: "local",
      runtimes: { gatewayEpoch: "epoch", statuses: [] },
    })
    emit({
      kind: "transcript",
      transcript: {
        sessionId: "00000000-0000-4000-8000-000000000001",
        messages: [],
        activity: null,
        approvals: [],
        revision: 1,
      },
    })
    expect(notified).toHaveBeenCalledTimes(0)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000001",
        ask: undefined,
        updatedAt: 2_000,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(1)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000001",
        ask: undefined,
        updatedAt: 2_000,
        running: true,
        plan: { completed: 1, inProgress: 1, total: 3 },
        revision: 2,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(1)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000001",
        ask: undefined,
        updatedAt: 2_001,
        revision: 3,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(2)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000001",
        updatedAt: 2_001,
        ask: {
          askId: "a".repeat(32),
          question: "Ship Friday?",
          choices: [
            { label: "Ship now", consequence: "Fast" },
            { label: "Monday", consequence: "Safe" },
          ],
          recommended: 0,
          reason: "Fast",
        },
        revision: 4,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(3)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000001",
        updatedAt: 2_001,
        ask: undefined,
        revision: 5,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(4)

    emit({
      kind: "session-removed",
      sessionId: "00000000-0000-4000-8000-000000000001",
      revision: 6,
    })
    expect(notified).toHaveBeenCalledTimes(5)

    emit({ kind: "resync" })
    expect(notified).toHaveBeenCalledTimes(6)

    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 3_000,
      }),
    })
    emit({
      kind: "session-removed",
      sessionId: "gw:org-acme:00000000-0000-4000-8000-000000000002",
      revision: 2,
    })
    expect(notified).toHaveBeenCalledTimes(6)

    await gateway.read("gw:org-acme:payments")
    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 3_001,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(7)

    unsubscribe()
    expect(changeListeners.size).toBe(0)
  })

  it("tracks only the most recently read workspace for change invalidation", async () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emit = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      activeWorkspaceId: () => "local",
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const notified = vi.fn()
    const unsubscribe = gateway.subscribe(notified)

    await gateway.read("gw:org-b:payments")
    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-b:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-b:payments",
        gatewayId: "org-b",
        updatedAt: 4_000,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(1)

    await gateway.read("gw:org-a:payments")
    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-b:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-b:payments",
        gatewayId: "org-b",
        updatedAt: 4_001,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(1)

    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-a:00000000-0000-4000-8000-000000000003",
        channelId: "gw:org-a:payments",
        gatewayId: "org-a",
        updatedAt: 4_002,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(2)

    await gateway.read(null)
    emit({
      kind: "session",
      session: makeSession({
        id: "gw:org-a:00000000-0000-4000-8000-000000000003",
        channelId: "gw:org-a:payments",
        gatewayId: "org-a",
        updatedAt: 4_003,
      }),
    })
    expect(notified).toHaveBeenCalledTimes(2)

    unsubscribe()
    expect(changeListeners.size).toBe(0)
  })

  it("ref-counts duplicate listener registrations and keeps handles single-use", () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const wsListeners = new Set<() => void>()
    const wsUnsubs: Array<ReturnType<typeof vi.fn>> = []
    const subscribeWorkspace = vi.fn((listener: () => void) => {
      wsListeners.add(listener)
      const unsub = vi.fn(() => {
        wsListeners.delete(listener)
      })
      wsUnsubs.push(unsub)
      return unsub
    })
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const changeUnsubs: Array<ReturnType<typeof vi.fn>> = []
    const subscribeChanges = vi.fn((listener: (update: WorkspaceUpdate) => void) => {
      changeListeners.add(listener)
      const unsub = vi.fn(() => {
        changeListeners.delete(listener)
      })
      changeUnsubs.push(unsub)
      return unsub
    })

    const gateway = decisionInsightsGateway({
      connected: async () => client,
      subscribeWorkspace,
      subscribeChanges,
    })

    const sameListener = vi.fn()
    const unsubFirst = gateway.subscribe(sameListener)
    const unsubSecond = gateway.subscribe(sameListener)

    expect(subscribeWorkspace).toHaveBeenCalledTimes(1)
    expect(subscribeChanges).toHaveBeenCalledTimes(1)
    expect(wsListeners.size).toBe(1)
    expect(changeListeners.size).toBe(1)

    unsubFirst()
    expect(wsListeners.size).toBe(1)
    expect(changeListeners.size).toBe(1)
    expect(wsUnsubs[0]).toHaveBeenCalledTimes(0)
    expect(changeUnsubs[0]).toHaveBeenCalledTimes(0)

    changeListeners.forEach((listener) => listener({ kind: "resync" }))
    expect(sameListener).toHaveBeenCalledTimes(1)

    unsubFirst()
    expect(wsListeners.size).toBe(1)
    expect(changeListeners.size).toBe(1)
    expect(wsUnsubs[0]).toHaveBeenCalledTimes(0)
    expect(changeUnsubs[0]).toHaveBeenCalledTimes(0)

    changeListeners.forEach((listener) => listener({ kind: "resync" }))
    expect(sameListener).toHaveBeenCalledTimes(2)

    unsubSecond()
    expect(wsListeners.size).toBe(0)
    expect(changeListeners.size).toBe(0)
    expect(wsUnsubs[0]).toHaveBeenCalledTimes(1)
    expect(changeUnsubs[0]).toHaveBeenCalledTimes(1)

    unsubSecond()
    expect(wsUnsubs[0]).toHaveBeenCalledTimes(1)
    expect(changeUnsubs[0]).toHaveBeenCalledTimes(1)
  })

  it("ignores stale double-unsubscribe calls across a re-subscription of the same listener", () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const subscribeChanges = vi.fn((listener: (update: WorkspaceUpdate) => void) => {
      changeListeners.add(listener)
      return () => {
        changeListeners.delete(listener)
      }
    })
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      subscribeChanges,
    })

    const listener = vi.fn()
    const unsub1 = gateway.subscribe(listener)
    unsub1()
    expect(changeListeners.size).toBe(0)

    const unsub2 = gateway.subscribe(listener)
    expect(subscribeChanges).toHaveBeenCalledTimes(2)
    expect(changeListeners.size).toBe(1)

    unsub1()
    expect(changeListeners.size).toBe(1)

    changeListeners.forEach((cb) => cb({ kind: "resync" }))
    expect(listener).toHaveBeenCalledTimes(1)

    unsub2()
    expect(changeListeners.size).toBe(0)
  })

  it("isolates throwing listeners during notify and explain and iterates a snapshot", async () => {
    const explainDecision = vi.fn().mockResolvedValue({
      askId: "a".repeat(32),
      reason: "Keep Fridays quiet",
      explainedAtMs: 2_000,
    })
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision,
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const throwing = vi.fn(() => {
      throw new Error("listener boom")
    })
    const surviving = vi.fn()
    const skipped = vi.fn()
    const addedDuringNotify = vi.fn()
    const unsubSkipped: { current?: () => void } = {}
    let unsubAdded: (() => void) | undefined
    const mutating = vi.fn(() => {
      unsubSkipped.current?.()
      if (!unsubAdded) {
        unsubAdded = gateway.subscribe(addedDuringNotify)
      }
    })

    const unsubThrowing = gateway.subscribe(throwing)
    const unsubMutating = gateway.subscribe(mutating)
    const unsubSurviving = gateway.subscribe(surviving)
    unsubSkipped.current = gateway.subscribe(skipped)

    changeListeners.forEach((listener) => listener({ kind: "resync" }))
    expect(throwing).toHaveBeenCalledTimes(1)
    expect(mutating).toHaveBeenCalledTimes(1)
    expect(surviving).toHaveBeenCalledTimes(1)
    expect(skipped).toHaveBeenCalledTimes(0)
    expect(addedDuringNotify).toHaveBeenCalledTimes(0)

    await expect(
      gateway.explain(
        "00000000-0000-4000-8000-000000000001",
        "a".repeat(32),
        "Keep Fridays quiet",
      ),
    ).resolves.toBe("saved")
    expect(throwing).toHaveBeenCalledTimes(2)
    expect(surviving).toHaveBeenCalledTimes(2)
    expect(addedDuringNotify).toHaveBeenCalledTimes(1)

    unsubThrowing()
    unsubMutating()
    unsubSurviving()
    unsubAdded?.()
  })

  it("clears the previously read remote workspace on workspace change and last unsubscribe", async () => {
    const client: DecisionInsightsClient = {
      conversation: {
        explainDecision: vi.fn(),
        decisionLog: vi.fn(),
        decisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      },
    }
    let active = "local"
    const wsListeners = new Set<() => void>()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emitChange = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      connected: async () => client,
      activeWorkspaceId: () => active,
      subscribeWorkspace: (listener) => {
        wsListeners.add(listener)
        return () => wsListeners.delete(listener)
      },
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const first = vi.fn()
    const unsubFirst = gateway.subscribe(first)

    await gateway.read("gw:org-acme:payments")
    emitChange({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 5_000,
      }),
    })
    expect(first).toHaveBeenCalledTimes(1)

    active = "org-other"
    wsListeners.forEach((listener) => listener())
    expect(first).toHaveBeenCalledTimes(2)

    emitChange({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 5_001,
      }),
    })
    expect(first).toHaveBeenCalledTimes(2)

    await gateway.read("gw:org-acme:payments")
    emitChange({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 5_002,
      }),
    })
    expect(first).toHaveBeenCalledTimes(3)

    unsubFirst()
    expect(changeListeners.size).toBe(0)

    const second = vi.fn()
    const unsubSecond = gateway.subscribe(second)
    emitChange({
      kind: "session",
      session: makeSession({
        id: "gw:org-acme:00000000-0000-4000-8000-000000000002",
        channelId: "gw:org-acme:payments",
        gatewayId: "org-acme",
        updatedAt: 5_003,
      }),
    })
    expect(second).toHaveBeenCalledTimes(0)

    emitChange({
      kind: "session",
      session: makeSession({
        id: "gw:org-other:00000000-0000-4000-8000-000000000003",
        channelId: "gw:org-other:payments",
        gatewayId: "org-other",
        updatedAt: 5_004,
      }),
    })
    expect(second).toHaveBeenCalledTimes(1)

    unsubSecond()
  })
})
