import { chatsStay } from "../../model/chat-place"
import { describe, expect, it, vi, type Mock } from "vitest"
import {
  SessionErrorCode,
  NessaRpcError,
  type DecisionsGetOverviewResult,
  type Following,
  type ProjectRulesFollowed,
} from "@nessa/client/internal"
import { decisionSettingsGateway } from "../../../settings/adapters/decision-settings-gateway"
import type { WorkspaceUpdate } from "../../application/ports"
import { DEFAULT_CHANNEL_ID } from "../../model/gateway-id"
import { questionsWaitingIn } from "../../model/waiting-decisions"
import type { SessionSummary } from "../../model/workspace-index"
import {
  decisionInsightsGateway,
  type DecisionInsightsClient,
} from "./decision-insights-gateway"
import { askFrom } from "./gateway-views"

interface FakeRulesFollowStream {
  readonly signal: AbortSignal | undefined
  readonly onState: ((state: string) => void) | undefined
  emit(revision: number, start?: boolean): void
  finish(): void
  fail(error: Error): void
}

function createFakeRulesFollow() {
  const streams: FakeRulesFollowStream[] = []
  let activeCount = 0
  const abortSpy = vi.fn()
  const followRules = vi.fn(
    (options?: {
      readonly signal?: AbortSignal
      readonly onState?: (state: string) => void
    }) => {
      activeCount += 1
      let closed = false
      const queue: Array<
        | {
            readonly kind: "value"
            readonly value: {
              start: boolean
              more: boolean
              changes: ProjectRulesFollowed[]
            }
          }
        | { readonly kind: "done" }
        | { readonly kind: "error"; readonly error: Error }
      > = []
      const waiters: Array<{
        resolve: (
          result: IteratorResult<{
            start: boolean
            more: boolean
            changes: ProjectRulesFollowed[]
          }>,
        ) => void
        reject: (error: unknown) => void
      }> = []
      const markClosed = () => {
        if (closed) return
        closed = true
        activeCount -= 1
      }
      const flush = () => {
        while (waiters.length > 0 && queue.length > 0) {
          const waiter = waiters.shift()!
          const item = queue.shift()!
          if (item.kind === "value") waiter.resolve({ value: item.value, done: false })
          else if (item.kind === "done") waiter.resolve({ value: undefined, done: true })
          else waiter.reject(item.error)
        }
      }
      const pushDone = () => {
        markClosed()
        queue.push({ kind: "done" })
        flush()
      }
      options?.signal?.addEventListener(
        "abort",
        () => {
          abortSpy()
          pushDone()
        },
        { once: true },
      )
      const handle: FakeRulesFollowStream = {
        signal: options?.signal,
        onState: options?.onState,
        emit(revision: number, start = true) {
          queue.push({
            kind: "value",
            value: { start, more: false, changes: [{ revision }] },
          })
          flush()
        },
        finish: pushDone,
        fail(error: Error) {
          markClosed()
          queue.push({ kind: "error", error })
          flush()
        },
      }
      streams.push(handle)
      const iterator: Following<ProjectRulesFollowed> = {
        [Symbol.asyncIterator]() {
          return iterator
        },
        next() {
          if (queue.length > 0) {
            const item = queue.shift()!
            if (item.kind === "value")
              return Promise.resolve({ value: item.value, done: false })
            if (item.kind === "done")
              return Promise.resolve({ value: undefined, done: true })
            return Promise.reject(item.error)
          }
          if (closed || options?.signal?.aborted) {
            return Promise.resolve({ value: undefined, done: true })
          }
          return new Promise((resolve, reject) => {
            waiters.push({ resolve, reject })
          })
        },
        return() {
          pushDone()
          return Promise.resolve({ value: undefined, done: true })
        },
        throw(error) {
          markClosed()
          return Promise.reject(error)
        },
      }
      return iterator
    },
  )
  return {
    followRules,
    streams,
    abortSpy,
    activeCount: () => activeCount,
  }
}

async function flushMicrotasks(): Promise<void> {
  for (let i = 0; i < 6; i += 1) {
    await Promise.resolve()
  }
}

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
  overrides: Partial<DecisionsGetOverviewResult> = {},
): DecisionsGetOverviewResult {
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
        name: "No project",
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
        canShowAnyway: false,
      },
    ],
    proposals: [],
    guesses: [],
    helper: {
      defaults: {
        screen: true,
        sendBack: false,
        easyChoices: "wait" as const,
        easyAfterSeconds: 300,
        askWhy: true,
        ruleQuestions: true,
      },
      revision: 1,
    },
    notes: [],
    truncated: false,
    notesTruncated: false,
    ...overrides,
  }
}

function makeClient({
  listRules = vi.fn().mockResolvedValue({
    projectId: "default",
    rules: [],
    proposals: [],
    truncated: false,
  }),
  changeRule = vi.fn().mockResolvedValue({ projectId: "default", truncated: false }),
  followRules,
  ...sessions
}: Partial<
  DecisionInsightsClient["sessions"] & DecisionInsightsClient["projects"]
> = {}): DecisionInsightsClient {
  return {
    projects: { listRules, changeRule, ...(followRules ? { followRules } : {}) },
    sessions: {
      explainDecision: vi.fn(),
      getDecisionOverview: vi.fn().mockResolvedValue(makeOverview()),
      getDecisionHelper: vi.fn().mockResolvedValue(makeOverview().helper),
      setDecisionHelper: vi.fn().mockResolvedValue({
        helper: {
          defaults: {
            screen: true,
            sendBack: false,
            easyChoices: "wait" as const,
            easyAfterSeconds: 300,
            askWhy: true,
            ruleQuestions: true,
          },
          rev: 2,
        },
      }),
      getDecisionHelperQueue: vi.fn().mockResolvedValue({
        screening: 0,
        returned: [],
        answered: [],
        truncated: false,
      }),
      showDecisionAnyway: vi.fn().mockResolvedValue({
        ask: {
          askId: "c".repeat(32),
          question: "Re-shown question",
          choices: [
            { label: "Yes", consequence: "Proceed." },
            { label: "No", consequence: "Stop." },
          ],
          recommended: 0,
          reason: "Re-surfaced",
          askedAtMs: 2_000,
          shownAtMs: 2_000,
        },
      }),
      deleteDecisionHelperNote: vi.fn().mockResolvedValue({ deleted: true }),
      ...sessions,
    },
  }
}

describe("decisionInsightsGateway", () => {
  it("reads decisions.getOverview and exposes live helper flags", async () => {
    const getDecisionOverview = vi.fn().mockResolvedValue(makeOverview())
    const client = makeClient({ getDecisionOverview })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
    })
    const insights = await gateway.read(null)
    expect(getDecisionOverview).toHaveBeenCalledWith({})
    expect(insights.projectId).toBeNull()
    expect(insights.totals.decided).toBe(1)
    expect(insights.totals.against).toBe(1)
    expect(insights.helper.defaults.askWhy).toBe(true)
    expect(insights.helper.defaults.ruleQuestions).toBe(true)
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
    const client = makeClient({ explainDecision })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
    })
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
      local: makeClient({ getDecisionOverview: localOverview }),
      "org-acme": makeClient({ getDecisionOverview: orgOverview }),
    }
    let active = "org-acme"
    const wsListeners = new Set<() => void>()
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    expect(orgOverview).toHaveBeenCalledWith({})
    expect(localOverview).not.toHaveBeenCalled()
    expect(orgInsights.projects[0]?.projectId).toBe("gw:org-acme:payments")

    wsListeners.forEach((listener) => listener())
    expect(notified).toHaveBeenCalledTimes(0)

    active = "local"
    wsListeners.forEach((listener) => listener())
    expect(notified).toHaveBeenCalledTimes(1)

    const localInsights = await gateway.read(null)
    expect(localOverview).toHaveBeenCalledWith({})
    expect(localInsights.projects[0]?.projectId).toBe(DEFAULT_CHANNEL_ID)

    unsubscribe()
    expect(wsListeners.size).toBe(0)
  })

  it("translates default and named channel IDs for local workspace overview and waiting counts", async () => {
    const getDecisionOverview = vi
      .fn()
      .mockResolvedValueOnce(
        makeOverview({
          projects: [
            {
              projectId: "default",
              name: "No project",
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

    const client = makeClient({ getDecisionOverview })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
    })

    const all = await gateway.read(null)
    expect(getDecisionOverview).toHaveBeenNthCalledWith(1, {})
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
    expect(getDecisionOverview).toHaveBeenNthCalledWith(2, { projectId: "default" })
    expect(defaultFiltered.projectId).toBe(DEFAULT_CHANNEL_ID)
    expect(defaultFiltered.projects[0]?.projectId).toBe(DEFAULT_CHANNEL_ID)

    const namedFiltered = await gateway.read("payments")
    expect(getDecisionOverview).toHaveBeenNthCalledWith(3, { projectId: "payments" })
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
              name: "No project",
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
        return makeClient({ getDecisionOverview: orgOverview })
      },
    )
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected,
      activeWorkspaceId: () => "org-acme",
    })

    const all = await gateway.read(null)
    expect(orgOverview).toHaveBeenNthCalledWith(1, {})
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
    expect(orgOverview).toHaveBeenNthCalledWith(2, { projectId: "default" })
    expect(defaultFiltered.projectId).toBe(`gw:org-acme:${DEFAULT_CHANNEL_ID}`)
    expect(defaultFiltered.projects[0]?.projectId).toBe(
      `gw:org-acme:${DEFAULT_CHANNEL_ID}`,
    )

    const namedFiltered = await gateway.read("gw:org-acme:payments")
    expect(connected).toHaveBeenLastCalledWith("org-acme")
    expect(orgOverview).toHaveBeenNthCalledWith(3, { projectId: "payments" })
    expect(namedFiltered.projectId).toBe("gw:org-acme:payments")
  })

  it("subscribes to workspace changes only while listeners exist and cleans up on last unsubscribe", () => {
    const client = makeClient()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const subscribeChanges = vi.fn((listener: (update: WorkspaceUpdate) => void) => {
      changeListeners.add(listener)
      return () => {
        changeListeners.delete(listener)
      }
    })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    const client = makeClient()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emit = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    const client = makeClient()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emit = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    const client = makeClient()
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
      chats: chatsStay,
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
    const client = makeClient()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const subscribeChanges = vi.fn((listener: (update: WorkspaceUpdate) => void) => {
      changeListeners.add(listener)
      return () => {
        changeListeners.delete(listener)
      }
    })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    const client = makeClient({ explainDecision })
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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
    const client = makeClient()
    let active = "local"
    const wsListeners = new Set<() => void>()
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emitChange = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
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

  it("wires live rules, changeRule, setHelper, extended overview, and projects.followRules lifecycle", async () => {
    const listRules = vi.fn().mockResolvedValue({
      projectId: "payments",
      items: [
        {
          ruleId: "rul_order",
          projectId: "payments",
          text: "Keep money event order.",
          state: "confirmed",
          revision: 2,
          source: {
            kind: "decision_ask",
            label: "From your reason",
            askId: "a".repeat(32),
          },
          updatedAtMs: 5_000,
        },
        {
          ruleId: "rul_retired",
          projectId: "payments",
          text: "Old rule.",
          state: "retired",
          revision: 3,
          source: { kind: "manual", label: "Project rule" },
          updatedAtMs: 4_000,
        },
      ],
      proposals: [],
      truncated: false,
    })
    const changeRule = vi
      .fn()
      .mockResolvedValueOnce({ projectId: "payments", truncated: false })
      .mockRejectedValueOnce(new NessaRpcError(SessionErrorCode.RevisionMoved, "stale"))
      .mockRejectedValueOnce(new NessaRpcError("not_allowed", "denied"))
      .mockRejectedValueOnce(new Error("offline"))
    const setDecisionHelper = vi
      .fn()
      .mockResolvedValueOnce({
        helper: {
          defaults: { askWhy: true, ruleQuestions: false },
          revision: 2,
        },
      })
      .mockRejectedValueOnce(new NessaRpcError(SessionErrorCode.RevisionMoved, "stale"))
    const getDecisionOverview = vi.fn().mockResolvedValue(
      makeOverview({
        projectId: "payments",
        totals: {
          decided: 3,
          byYou: 3,
          byHelper: 0,
          against: 1,
          sentBack: 0,
          guessed: 0,
          predicted: 0,
          rules: 1,
        },
        proposals: [
          {
            proposalId: "prp_1",
            projectId: "payments",
            text: "Keep order across retries.",
            proposer: "helper",
            source: { kind: "decision_ask", label: "Proposed from decision" },
            ruleId: "rul_order",
            baseRevision: 1,
            stale: true,
            createdAtMs: 4_000,
          },
        ],
        guesses: [{ text: "Refund delay", count: 2 }],
        nextQuestion: {
          sessionId: "00000000-0000-4000-8000-000000000010",
          askId: "b".repeat(32),
          question: "Make refund delay a rule?",
        },
        helper: {
          defaults: {
            screen: true,
            sendBack: false,
            easyChoices: "wait" as const,
            easyAfterSeconds: 300,
            askWhy: true,
            ruleQuestions: true,
          },
          own: {
            screen: true,
            sendBack: true,
            easyChoices: "wait" as const,
            easyAfterSeconds: 300,
            askWhy: true,
            ruleQuestions: false,
          },
          revision: 4,
        },
        notes: [],
      }),
    )

    const rulesFollow = createFakeRulesFollow()
    const client = makeClient({
      listRules,
      changeRule,
      setDecisionHelper,
      getDecisionOverview,
      followRules: rulesFollow.followRules,
    })
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
      activeWorkspaceId: () => "org-acme",
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const rules = await gateway.rules("gw:org-acme:payments")
    expect(listRules).toHaveBeenCalledWith({ projectId: "payments" })
    expect(rules).toEqual({
      rules: [
        {
          id: "rul_order",
          rev: 2,
          text: "Keep money event order.",
          source: "From your reason",
          from: { askId: "a".repeat(32) },
        },
      ],
      truncated: false,
    })

    const overview = await gateway.read("gw:org-acme:payments")
    expect(overview.totals.rules).toBe(1)
    expect(overview.proposals).toEqual([
      {
        id: "prp_1",
        text: "Keep order across retries.",
        source: "Proposed from decision",
        ruleId: "rul_order",
        baseRev: 1,
        stale: true,
      },
    ])
    expect(overview.guesses).toEqual([{ text: "Refund delay", count: 2 }])
    expect(overview.nextQuestion).toEqual({
      sessionId: "gw:org-acme:00000000-0000-4000-8000-000000000010",
      askId: "b".repeat(32),
      question: "Make refund delay a rule?",
    })
    expect(overview.helper.own?.ruleQuestions).toBe(false)
    expect(overview.helper.rev).toBe(4)

    const notified = vi.fn()
    const unsub1 = gateway.subscribe(notified)
    const unsub2 = gateway.subscribe(vi.fn())
    await flushMicrotasks()
    expect(rulesFollow.followRules).toHaveBeenCalledTimes(1)
    expect(rulesFollow.activeCount()).toBe(1)

    rulesFollow.streams[0]!.emit(0)
    await flushMicrotasks()
    expect(notified).toHaveBeenCalledTimes(0)

    rulesFollow.streams[0]!.emit(1)
    await flushMicrotasks()
    expect(notified).toHaveBeenCalledTimes(1)

    await expect(
      gateway.changeRule("gw:org-acme:payments", {
        kind: "accept",
        proposalId: "prp_1",
        text: "Updated",
        ruleId: "rul_order",
        baseRev: 2,
      }),
    ).resolves.toBe("done")
    expect(changeRule).toHaveBeenNthCalledWith(1, {
      projectId: "payments",
      action: "confirm",
      proposalId: "prp_1",
      text: "Updated",
      ruleId: "rul_order",
      ifRevision: 2,
    })
    expect(notified).toHaveBeenCalledTimes(2)

    await expect(
      gateway.changeRule("gw:org-acme:payments", {
        kind: "edit",
        ruleId: "rul_order",
        baseRev: 1,
        text: "Stale edit",
      }),
    ).resolves.toBe("stale")
    expect(notified).toHaveBeenCalledTimes(3)

    await expect(
      gateway.changeRule("gw:org-acme:payments", {
        kind: "decline",
        askId: "b".repeat(32),
      }),
    ).resolves.toBe("refused")

    await expect(
      gateway.changeRule("gw:org-acme:payments", {
        kind: "retire",
        ruleId: "rul_order",
        baseRev: 2,
      }),
    ).resolves.toBe("unavailable")

    await expect(
      gateway.setHelper(
        "gw:org-acme:payments",
        { kind: "set", key: "ruleQuestions", on: false },
        4,
      ),
    ).resolves.toMatchObject({ status: "done", helper: { rev: 2 } })
    expect(setDecisionHelper).toHaveBeenNthCalledWith(1, {
      projectId: "payments",
      change: { kind: "set", key: "ruleQuestions", value: false },
      ifRevision: 4,
    })
    await expect(
      gateway.setHelper("gw:org-acme:payments", { kind: "inherit" }, 4),
    ).resolves.toEqual({ status: "stale" })
    changeListeners.forEach((l) => l({ kind: "resync" }))
    await flushMicrotasks()
    expect(rulesFollow.abortSpy).toHaveBeenCalledTimes(1)
    expect(rulesFollow.followRules).toHaveBeenCalledTimes(2)

    unsub1()
    expect(rulesFollow.activeCount()).toBe(1)
    unsub2()
    expect(rulesFollow.activeCount()).toBe(0)
    expect(rulesFollow.abortSpy).toHaveBeenCalledTimes(2)
  })

  it("preserves ask.kind and assumption.rule reference in askFrom", () => {
    const mapped = askFrom({
      askId: "a".repeat(32),
      kind: "rule",
      question: "Make this a rule?",
      choices: [
        { label: "Make it a rule", consequence: "Followed." },
        { label: "Ask me each time", consequence: "Declined." },
      ],
      recommended: 0,
      reason: "Guessed twice.",
      askedAtMs: 1_000,
      assumptions: [
        {
          text: "Money events keep order.",
          basis: "rule",
          rule: { id: "rul_order", revision: 2 },
        },
        { text: "Refund can wait.", basis: "guess" },
        { text: "Stripe retries.", basis: "fact" },
      ],
    })
    expect(mapped.kind).toBe("rule")
    expect(mapped.assumptions).toEqual([
      {
        text: "Money events keep order.",
        basis: "rule",
        rule: { id: "rul_order", rev: 2 },
      },
      { text: "Refund can wait.", basis: "guess" },
      { text: "Stripe retries.", basis: "fact" },
    ])
  })

  it("attaches projects.followRules for readGatewayId when read ran before subscribe", async () => {
    const localFollow = createFakeRulesFollow()
    const remoteFollow = createFakeRulesFollow()
    const localClient = makeClient({ followRules: localFollow.followRules })
    const remoteClient = makeClient({ followRules: remoteFollow.followRules })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async (workspaceId) =>
        workspaceId === "gw-b" ? remoteClient : localClient,
      activeWorkspaceId: () => "local",
    })

    await gateway.read("gw:gw-b:payments")
    const listener = vi.fn()
    const unsubscribe = gateway.subscribe(listener)
    await flushMicrotasks()

    expect(remoteFollow.activeCount()).toBe(1)
    remoteFollow.streams[0]!.emit(1)
    await flushMicrotasks()
    expect(listener).toHaveBeenCalledTimes(1)
    unsubscribe()
    expect(remoteFollow.activeCount()).toBe(0)
  })

  it("guards projects.followRules against stale streams, re-entrant stop, and stream termination", async () => {
    const rulesFollow = createFakeRulesFollow()
    const client = makeClient({ followRules: rulesFollow.followRules })
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
      activeWorkspaceId: () => "org-acme",
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })

    const notified = vi.fn()
    const unsub = gateway.subscribe(notified)
    await flushMicrotasks()
    expect(rulesFollow.streams).toHaveLength(1)
    const first = rulesFollow.streams[0]!

    changeListeners.forEach((l) => l({ kind: "resync" }))
    await flushMicrotasks()
    expect(rulesFollow.streams).toHaveLength(2)
    notified.mockClear()

    first.emit(99)
    await flushMicrotasks()
    expect(notified).not.toHaveBeenCalled()

    rulesFollow.streams[1]!.fail(new Error("refused"))
    await flushMicrotasks()
    expect(rulesFollow.activeCount()).toBe(0)

    await gateway.read("gw:org-acme:payments")
    await flushMicrotasks()
    expect(rulesFollow.streams).toHaveLength(3)
    expect(rulesFollow.activeCount()).toBe(1)

    let unsubReentrant: () => void = () => {}
    const reentrantNotified = vi.fn(() => {
      unsubReentrant()
    })
    unsub()
    unsubReentrant = gateway.subscribe(reentrantNotified)
    await flushMicrotasks()
    const active = rulesFollow.streams.at(-1)!
    active.emit(1)
    active.emit(2)
    await flushMicrotasks()
    expect(reentrantNotified).toHaveBeenCalledTimes(1)
    expect(active.signal?.aborted).toBe(true)
    expect(rulesFollow.activeCount()).toBe(0)
  })

  it("refreshes on initial revision > 0 and on reconnect reopen at revision 0", async () => {
    const firstFollow = createFakeRulesFollow()
    const secondFollow = createFakeRulesFollow()
    const gateway1 = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => makeClient({ followRules: firstFollow.followRules }),
      activeWorkspaceId: () => "org-acme",
    })
    const notified1 = vi.fn()
    const unsub1 = gateway1.subscribe(notified1)
    await flushMicrotasks()

    firstFollow.streams[0]!.emit(0)
    await flushMicrotasks()
    expect(notified1).toHaveBeenCalledTimes(0)

    firstFollow.streams[0]!.emit(0)
    await flushMicrotasks()
    expect(notified1).toHaveBeenCalledTimes(1)
    unsub1()

    const gateway2 = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => makeClient({ followRules: secondFollow.followRules }),
      activeWorkspaceId: () => "org-acme",
    })
    const notified2 = vi.fn()
    const unsub2 = gateway2.subscribe(notified2)
    await flushMicrotasks()

    secondFollow.streams[0]!.emit(1)
    await flushMicrotasks()
    expect(notified2).toHaveBeenCalledTimes(1)
    unsub2()
  })

  it("does not leak follows across same-workspace removal, readGatewayId rotation, or out-of-order connected()", async () => {
    let workspaceIds: string[] = ["local", "ssh"]
    const workspaceListeners = new Set<() => void>()
    const localFollow = createFakeRulesFollow()
    const sshFollow = createFakeRulesFollow()
    const remoteAFollow = createFakeRulesFollow()
    const remoteBFollow = createFakeRulesFollow()
    const remoteAClient = makeClient({ followRules: remoteAFollow.followRules })
    const remoteBClient = makeClient({ followRules: remoteBFollow.followRules })
    let resolveSsh: ((client: DecisionInsightsClient) => void) | undefined
    const sshPromise = new Promise<DecisionInsightsClient>((resolve) => {
      resolveSsh = resolve
    })
    const localClient = makeClient({ followRules: localFollow.followRules })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: (id) => {
        if (id === "ssh") return sshPromise
        if (id === "gw-a") return Promise.resolve(remoteAClient)
        if (id === "gw-b") return Promise.resolve(remoteBClient)
        return Promise.resolve(localClient)
      },
      activeWorkspaceId: () => "local",
      workspaceGatewayIds: () => workspaceIds,
      subscribeWorkspace: (listener) => {
        workspaceListeners.add(listener)
        return () => workspaceListeners.delete(listener)
      },
    })

    const unsub = gateway.subscribe(vi.fn())
    await flushMicrotasks()
    expect(localFollow.activeCount()).toBe(1)

    workspaceIds = ["local"]
    workspaceListeners.forEach((l) => l())
    resolveSsh!(makeClient({ followRules: sshFollow.followRules }))
    await flushMicrotasks()
    expect(sshFollow.followRules).not.toHaveBeenCalled()
    expect(sshFollow.activeCount()).toBe(0)

    await gateway.read("gw:gw-a:payments")
    await flushMicrotasks()
    expect(remoteAFollow.activeCount()).toBe(1)

    await gateway.read("gw:gw-b:payments")
    await flushMicrotasks()
    expect(remoteAFollow.activeCount()).toBe(0)
    expect(remoteBFollow.activeCount()).toBe(1)
    unsub()

    const c1Follow = createFakeRulesFollow()
    const c2Follow = createFakeRulesFollow()
    const c1 = makeClient({ followRules: c1Follow.followRules })
    const c2 = makeClient({ followRules: c2Follow.followRules })
    let resolveSlow: ((client: DecisionInsightsClient) => void) | undefined
    let callCount = 0
    const rotated = decisionInsightsGateway({
      chats: chatsStay,
      connected: () => {
        callCount += 1
        if (callCount === 1) {
          return new Promise<DecisionInsightsClient>((resolve) => {
            resolveSlow = resolve
          })
        }
        return Promise.resolve(c2)
      },
      activeWorkspaceId: () => "local",
    })
    const notified = vi.fn()
    const unsubRotated = rotated.subscribe(notified)
    await rotated.read(null)
    await flushMicrotasks()
    expect(c2Follow.activeCount()).toBe(1)

    resolveSlow!(c1)
    await flushMicrotasks()
    expect(c1Follow.followRules).not.toHaveBeenCalled()
    expect(c2Follow.activeCount()).toBe(1)

    c2Follow.streams[0]!.emit(1)
    await flushMicrotasks()
    expect(notified).toHaveBeenCalledTimes(1)
    unsubRotated()
  })

  it("[PRUL-011|test|rule-for-all-projects-ui] reads and changes the person's own rules under all, on the gateway they came from", async () => {
    const own = {
      ruleId: "rul_friday",
      projectId: "all",
      text: "Never ship on Fridays.",
      state: "confirmed",
      revision: 1,
      source: { kind: "manual", label: "Your rule" },
      updatedAtMs: 5_000,
    }
    const listRules = vi.fn().mockResolvedValue({
      projectId: "all",
      items: [own],
      proposals: [],
      truncated: false,
    })
    const changeRule = vi.fn().mockResolvedValue({ projectId: "all", truncated: false })
    const client = makeClient({ listRules, changeRule })
    const asked: string[] = []
    const gateway = decisionInsightsGateway({
      connected: (gatewayId) => {
        asked.push(gatewayId)
        return Promise.resolve(client)
      },
      activeWorkspaceId: () => "local",
      chats: chatsStay,
    })
    const listed = await gateway.rules(null)
    expect(listRules).toHaveBeenLastCalledWith({ projectId: "all" })
    expect(asked.at(-1)).toBe("local")
    expect(listed.rules[0]?.text).toBe("Never ship on Fridays.")
    await gateway.changeRule(null, { kind: "confirm", text: "Small steps." })
    expect(changeRule).toHaveBeenLastCalledWith({
      projectId: "all",
      action: "confirm",
      text: "Small steps.",
      source: { kind: "manual", label: "Your rule" },
    })

    const inProject = await gateway.rules("gw:org-acme:payments")
    const from = inProject.rules[0]?.allProjectsId
    expect(from).toBe("gw:org-acme:all")
    await gateway.changeRule(from ?? "", {
      kind: "retire",
      ruleId: "rul_friday",
      baseRev: 1,
    })
    expect(asked.at(-1)).toBe("org-acme")
    expect(changeRule).toHaveBeenLastCalledWith({
      projectId: "all",
      action: "retire",
      ruleId: "rul_friday",
      ifRevision: 1,
    })
  })

  it("preserves truncated true and false from projects.listRules", async () => {
    const listRules = vi
      .fn()
      .mockResolvedValueOnce({
        items: [
          {
            ruleId: "rul_1",
            revision: 1,
            text: "First rule.",
            state: "confirmed",
            source: { kind: "manual", label: "Project rule" },
          },
        ],
        truncated: true,
      })
      .mockResolvedValueOnce({
        items: [
          {
            ruleId: "rul_1",
            revision: 1,
            text: "First rule.",
            state: "confirmed",
            source: { kind: "manual", label: "Project rule" },
          },
        ],
        truncated: false,
      })
    const client = makeClient({ listRules })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
      activeWorkspaceId: () => "org-acme",
    })

    const cut = await gateway.rules("gw:org-acme:payments")
    expect(cut.truncated).toBe(true)
    expect(cut.rules).toHaveLength(1)

    const whole = await gateway.rules("gw:org-acme:payments")
    expect(whole.truncated).toBe(false)
    expect(whole.rules).toHaveLength(1)
  })

  it("loads live helperQueue, notes, showAnyway, forgetNote, and helper model changes", async () => {
    const getDecisionHelperQueue = vi.fn().mockResolvedValue({
      screening: 2,
      returned: [
        {
          sessionId: "00000000-0000-4000-8000-000000000021",
          askId: "d".repeat(32),
          question: "Use Redis?",
          why: "Already decided in rule rul_cache.",
          atMs: 5_000,
        },
      ],
      answered: [],
      truncated: false,
    })
    const showDecisionAnyway = vi.fn().mockResolvedValue({
      ask: {
        askId: "e".repeat(32),
        question: "Use Redis?",
        choices: [
          { label: "Redis", consequence: "Fast." },
          { label: "Postgres", consequence: "Simple." },
        ],
        recommended: 0,
        reason: "Fast.",
        askedAtMs: 6_000,
        shownAtMs: 6_000,
      },
    })
    const deleteDecisionHelperNote = vi.fn().mockResolvedValue({ deleted: true })
    const setDecisionHelper = vi.fn().mockResolvedValue({
      helper: {
        defaults: {
          screen: true,
          sendBack: true,
          easyChoices: "wait" as const,
          easyAfterSeconds: 300,
          askWhy: true,
          ruleQuestions: true,
          agent: "claude",
          model: "claude-sonnet-4",
        },
        revision: 2,
      },
    })
    const getDecisionOverview = vi.fn().mockResolvedValue(
      makeOverview({
        notes: [
          {
            noteId: "note_1",
            text: "Prefers reversible rollouts.",
            source: "Learned from your decisions",
            projectId: "payments",
          },
        ],
      }),
    )
    const client = makeClient({
      getDecisionHelperQueue,
      showDecisionAnyway,
      deleteDecisionHelperNote,
      setDecisionHelper,
      getDecisionOverview,
    })
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
      activeWorkspaceId: () => "org-acme",
    })

    const unsub = gateway.subscribe(() => undefined)
    await new Promise((resolve) => setTimeout(resolve, 0))
    const queue = gateway.queue()
    expect(queue.screening).toBe(2)
    expect(queue.returned).toEqual([
      {
        sessionId: "gw:org-acme:00000000-0000-4000-8000-000000000021",
        askId: "d".repeat(32),
        question: "Use Redis?",
        why: "Already decided in rule rul_cache.",
        atMs: 5_000,
      },
    ])

    const overview = await gateway.read("gw:org-acme:payments")
    expect(overview.notes).toEqual([
      {
        id: "gw:org-acme:note_1",
        text: "Prefers reversible rollouts.",
        source: "Learned from your decisions",
        projectId: "gw:org-acme:payments",
      },
    ])

    await expect(
      gateway.showAnyway(
        "gw:org-acme:00000000-0000-4000-8000-000000000021",
        "d".repeat(32),
      ),
    ).resolves.toEqual({ answer: "shown", askId: "e".repeat(32) })
    expect(showDecisionAnyway).toHaveBeenCalledWith({
      sessionId: "00000000-0000-4000-8000-000000000021",
      askId: "d".repeat(32),
    })

    await expect(gateway.forgetNote("gw:org-acme:note_1")).resolves.toBe("done")
    expect(deleteDecisionHelperNote).toHaveBeenCalledWith({ noteId: "note_1" })
    deleteDecisionHelperNote.mockResolvedValueOnce({ deleted: false })
    await expect(gateway.forgetNote("gw:org-acme:note_1")).resolves.toBe("gone")

    await expect(
      gateway.setHelper(
        null,
        { kind: "setModel", agent: "claude", model: "claude-sonnet-4" },
        1,
      ),
    ).resolves.toEqual({
      status: "done",
      helper: {
        defaults: {
          screen: true,
          sendBack: true,
          easyChoices: "wait" as const,
          easyAfterSeconds: 300,
          askWhy: true,
          ruleQuestions: true,
          agent: "claude",
          model: "claude-sonnet-4",
        },
        rev: 2,
      },
    })
    expect(setDecisionHelper).toHaveBeenCalledWith({
      change: { kind: "setModel", agent: "claude", model: "claude-sonnet-4" },
      ifRevision: 1,
    })

    await expect(
      gateway.setHelper(null, { kind: "clearModel" }, 2),
    ).resolves.toMatchObject({ status: "done" })
    expect(setDecisionHelper).toHaveBeenLastCalledWith({
      change: { kind: "clearModel" },
      ifRevision: 2,
    })
    unsub()
  })

  it("[DHLP-013|test|one-easy-choice-setting] Settings and the composer read and save through the same source as the Overview", async () => {
    const flags = makeOverview().helper.defaults
    const kept = {
      defaults: flags,
      own: { ...flags, easyChoices: "helper" as const, easyAfterSeconds: 600 },
      revision: 4,
    }
    const getDecisionHelper = vi.fn().mockResolvedValue(kept)
    const setDecisionHelper = vi
      .fn()
      .mockResolvedValue({ helper: { defaults: flags, revision: 5 } })
    const client = makeClient({ getDecisionHelper, setDecisionHelper })
    const reached: string[] = []
    const insights = decisionInsightsGateway({
      chats: chatsStay,
      connected: async (gatewayId) => {
        reached.push(gatewayId)
        return client
      },
      activeWorkspaceId: () => "org-acme",
    })
    const changed = vi.fn()
    const unsubscribe = insights.subscribe(changed)
    const settings = decisionSettingsGateway(insights)
    reached.length = 0

    await expect(settings.read()).resolves.toEqual({
      easyChoices: "helper",
      easyAfterSeconds: 600,
      screen: true,
      rev: 4,
    })
    await settings.read("gw:org-other:payments")
    expect(getDecisionHelper.mock.calls).toEqual([[{}], [{ projectId: "payments" }]])
    expect(reached).toEqual(["org-acme", "org-other"])

    changed.mockClear()
    const next = {
      easyChoices: "wait",
      easyAfterSeconds: 300,
      screen: true,
      rev: 4,
    } as const
    await expect(settings.set(next)).resolves.toEqual({
      easyChoices: "wait",
      easyAfterSeconds: 300,
      screen: true,
      rev: 5,
    })
    expect(setDecisionHelper).toHaveBeenCalledWith({
      change: { kind: "setEasyChoices", easyChoices: "wait", easyAfterSeconds: 300 },
      ifRevision: 4,
    })
    expect(changed).toHaveBeenCalled()

    setDecisionHelper.mockRejectedValueOnce(
      new NessaRpcError(SessionErrorCode.RevisionMoved, "changed elsewhere"),
    )
    await expect(settings.set(next)).rejects.toThrow("stale")
    unsubscribe()
  })

  it("[DHLP-002|test|screening-transition-refreshes-queue] refreshes helper queue and notifies when an ask transitions from screening to surfaced on the same askId", async () => {
    const getDecisionHelperQueue = vi
      .fn()
      .mockResolvedValueOnce({ screening: 1, returned: [], answered: [] })
      .mockResolvedValueOnce({ screening: 1, returned: [], answered: [] })
      .mockResolvedValueOnce({ screening: 0, returned: [], answered: [] })
    const client = makeClient({ getDecisionHelperQueue })
    const changeListeners = new Set<(update: WorkspaceUpdate) => void>()
    const emit = (update: WorkspaceUpdate) => {
      changeListeners.forEach((listener) => listener(update))
    }
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => client,
      activeWorkspaceId: () => "local",
      subscribeChanges: (listener) => {
        changeListeners.add(listener)
        return () => changeListeners.delete(listener)
      },
    })
    const notified = vi.fn()
    const unsub = gateway.subscribe(notified)
    await new Promise((resolve) => setTimeout(resolve, 0))
    const callsAfterMount = notified.mock.calls.length

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000099",
        updatedAt: 5_000,
        ask: {
          askId: "f".repeat(32),
          question: "Use Redis?",
          choices: [
            { label: "Yes", consequence: "Fast" },
            { label: "No", consequence: "Simple" },
          ],
          recommended: 0,
          reason: "Fast",
          screeningDeadlineMs: 25_000,
        },
        revision: 1,
      }),
    })
    expect(notified.mock.calls.length).toBe(callsAfterMount + 1)

    emit({
      kind: "session",
      session: makeSession({
        id: "00000000-0000-4000-8000-000000000099",
        updatedAt: 5_000,
        ask: {
          askId: "f".repeat(32),
          question: "Use Redis?",
          choices: [
            { label: "Yes", consequence: "Fast" },
            { label: "No", consequence: "Simple" },
          ],
          recommended: 0,
          reason: "Fast",
          shownAtMs: 7_000,
          stakes: "high",
          whyYou: "Production latency depends on this.",
        },
        revision: 2,
      }),
    })
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(notified.mock.calls.length).toBeGreaterThanOrEqual(callsAfterMount + 2)
    expect(getDecisionHelperQueue).toHaveBeenCalledTimes(3)
    expect(gateway.queue().screening).toBe(0)
    unsub()
  })

  const returnedRow = (at: number, question: string) => ({
    sessionId: `00000000-0000-4000-8000-00000000000${at}`,
    askId: String(at).repeat(32),
    question,
    why: "A rule covers it.",
    atMs: 1,
  })
  const tick = () => new Promise((resolve) => setTimeout(resolve, 0))
  const queueOf = (...questions: readonly string[]) => ({
    screening: 1,
    returned: questions.map((question, at) => returnedRow(at + 1, question)),
    answered: [],
    truncated: false,
  })

  it("[DHLP-010|test|queue-per-gateway] joins the queues of the active workspace's gateways and drops them all on a switch", async () => {
    let active = "local"
    const queues: Record<string, DecisionInsightsClient> = {
      local: makeClient({
        getDecisionHelperQueue: vi.fn().mockResolvedValue(queueOf("On this Mac?")),
      }),
      ssh: makeClient({
        getDecisionHelperQueue: vi
          .fn()
          .mockResolvedValue({ ...queueOf("On the box?"), truncated: true }),
      }),
      org: makeClient({
        getDecisionHelperQueue: vi.fn().mockResolvedValue(queueOf("In the org?")),
      }),
    }
    const wsListeners = new Set<() => void>()
    let local = ["local", "ssh"]
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async (gatewayId) => queues[gatewayId]!,
      activeWorkspaceId: () => active,
      workspaceGatewayIds: () => (active === "local" ? local : [active]),
      subscribeWorkspace: (listener) => {
        wsListeners.add(listener)
        return () => wsListeners.delete(listener)
      },
    })
    const asked = () => gateway.queue().returned.map((each) => each.question)
    const unsub = gateway.subscribe(() => undefined)
    await tick()
    expect(asked()).toEqual(["On this Mac?", "On the box?"])
    expect(gateway.queue()).toMatchObject({ screening: 2, truncated: true })
    expect(gateway.queue()).toBe(gateway.queue())

    await gateway.read("gw:org:payments")
    await gateway.showAnyway(
      "gw:org:00000000-0000-4000-8000-000000000001",
      "1".repeat(32),
    )
    await tick()
    expect(asked()).toEqual(["On this Mac?", "On the box?"])

    local = ["local"]
    wsListeners.forEach((listener) => listener())
    expect(asked()).toEqual(["On this Mac?"])
    expect(gateway.queue().truncated).toBe(false)

    active = "org"
    wsListeners.forEach((listener) => listener())
    expect(asked()).toEqual([])
    await tick()
    expect(asked()).toEqual(["In the org?"])
    unsub()
  })

  it("[DHLP-010|test|queue-read-coalesced] keeps one queue read in flight and one after it, and ends on the last answer", async () => {
    const answers: ((value: ReturnType<typeof queueOf>) => void)[] = []
    const getDecisionHelperQueue = vi.fn(
      () =>
        new Promise<ReturnType<typeof queueOf>>((resolve) => {
          answers.push(resolve)
        }),
    )
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => makeClient({ getDecisionHelperQueue }),
    })
    const unsub = gateway.subscribe(() => undefined)
    await tick()
    gateway.readQueueAgain()
    gateway.readQueueAgain()
    gateway.readQueueAgain()
    await tick()
    expect(getDecisionHelperQueue).toHaveBeenCalledTimes(1)
    answers[0]?.(queueOf("Old?"))
    await tick()
    expect(getDecisionHelperQueue).toHaveBeenCalledTimes(2)
    answers[1]?.(queueOf("New?"))
    await tick()
    expect(getDecisionHelperQueue).toHaveBeenCalledTimes(2)
    expect(gateway.queue().returned.map((each) => each.question)).toEqual(["New?"])
    unsub()
  })

  it("[DHLP-010|test|queue-read-failure] says a queue read failed, keeps the rows it had, and recovers when read again", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => {})
    const getDecisionHelperQueue = vi
      .fn()
      .mockResolvedValueOnce(queueOf("Kept?"))
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValueOnce(queueOf("Kept?"))
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async () => makeClient({ getDecisionHelperQueue }),
    })
    const notified = vi.fn()
    const unsub = gateway.subscribe(notified)
    await tick()
    notified.mockClear()
    gateway.readQueueAgain()
    await tick()
    expect(gateway.queue()).toMatchObject({ failed: true, screening: 0 })
    expect(gateway.queue().returned).toHaveLength(1)
    expect(notified).toHaveBeenCalledTimes(1)
    expect(logged).toHaveBeenCalledWith(
      "Reading the decision helper's queue failed",
      expect.any(Error),
    )
    gateway.readQueueAgain()
    await tick()
    expect(gateway.queue()).toMatchObject({ failed: false, screening: 1 })
    unsub()
    logged.mockRestore()
  })

  it("[DHLP-010|test|show-anyway-answers] says why a returned question could not be shown again", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => {})
    const session = "00000000-0000-4000-8000-000000000001"
    for (const [error, answer] of [
      [new NessaRpcError("ask_not_returned", "again"), "not-returned"],
      [new NessaRpcError("stale_permission", "open"), "another-open"],
      [new NessaRpcError("session_deleted", "gone"), "deleted"],
      [new NessaRpcError("session_not_found", "gone"), "deleted"],
      [new NessaRpcError("not_allowed", "no"), "refused"],
      [new Error("offline"), "unavailable"],
    ] as const) {
      const gateway = decisionInsightsGateway({
        chats: chatsStay,
        connected: async () =>
          makeClient({ showDecisionAnyway: vi.fn().mockRejectedValue(error) }),
      })
      expect(await gateway.showAnyway(session, "a".repeat(32))).toEqual({ answer })
    }
    logged.mockRestore()
  })

  it("[DHLP-009|test|note-keeps-its-gateway] deletes a note at the gateway it was read from, whatever is read since", async () => {
    type DeleteHelperNote = NonNullable<
      DecisionInsightsClient["sessions"]["deleteDecisionHelperNote"]
    >
    const forgets: Record<string, Mock<DeleteHelperNote>> = {
      "org-a": vi.fn<DeleteHelperNote>().mockResolvedValue({ deleted: true }),
      "org-b": vi.fn<DeleteHelperNote>().mockResolvedValue({ deleted: true }),
    }
    const note = { noteId: "note_1", text: "Prefers small steps.", source: "3 decisions" }
    const gateway = decisionInsightsGateway({
      chats: chatsStay,
      connected: async (gatewayId) =>
        makeClient({
          deleteDecisionHelperNote: forgets[gatewayId]!,
          getDecisionOverview: vi
            .fn()
            .mockResolvedValue(makeOverview({ notes: [note], notesTruncated: true })),
        }),
      activeWorkspaceId: () => "org-a",
    })
    const read = await gateway.read(null)
    expect(read.notesTruncated).toBe(true)
    await gateway.read("gw:org-b:payments")
    await expect(gateway.forgetNote(read.notes[0]!.id)).resolves.toBe("done")
    expect(forgets["org-a"]).toHaveBeenCalledWith({ noteId: "note_1" })
    expect(forgets["org-b"]).not.toHaveBeenCalled()
  })
})
