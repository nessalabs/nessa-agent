import { describe, expect, it, vi } from "vitest"
import { createSubscriptionApi, type SubscriptionPort } from "./subscription-api.js"
import { createIssueApi } from "./issue-api.js"
import { issueRefusal } from "../application/issue-error.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { ConnectionState } from "../application/managed-session.js"
import {
  ProductEvent,
  ProductMethod,
  maxIssueCountsProjects,
  type IssueCard,
} from "../generated/product.js"

const head = { incarnation: "inc-1", changeSeq: 10 }

function card(issueId: string, changeSeq: number): IssueCard {
  return {
    issueId: `iss_${issueId.padStart(32, "0")}`,
    number: Number(issueId),
    projectId: "default",
    title: `Issue ${issueId}`,
    descriptionBytes: 0,
    status: "todo",
    priority: "none",
    labels: [],
    external: [],
    createdBy: { kind: "person", id: "owner" },
    createdAt: 1,
    updatedAt: 1,
    version: 1,
    changeSeq,
    helpers: [],
    helperCount: 0,
    entryCount: 0,
    lastEntryAt: 1,
    childCount: 0,
    doneChildren: 0,
  } as IssueCard
}

function port(reply: (method: string, params: unknown) => unknown) {
  const handlers = new Map<string, Set<(payload: unknown) => void>>()
  const states = new Set<(state: ConnectionState) => void>()
  const request = vi.fn(async (method: string, params: unknown) => reply(method, params))
  const session: SubscriptionPort = {
    request,
    onEvent: (event, handler) => {
      const set = handlers.get(event) ?? new Set()
      set.add(handler)
      handlers.set(event, set)
      return () => set.delete(handler)
    },
    onState: (handler) => {
      states.add(handler)
      return () => states.delete(handler)
    },
  }
  return {
    session,
    request,
    emit: (event: string, payload: unknown) => {
      for (const handler of handlers.get(event) ?? []) handler(payload)
    },
    state: (state: ConnectionState) => {
      for (const handler of states) handler(state)
    },
  }
}

const subscribed = { subscriptionId: "7", head, resumed: false }

describe("issue feed", () => {
  it("answers the head and whether it resumed, and hands frames over in order", async () => {
    const wire = port(() => subscribed)
    const handlers = { changes: vi.fn(), ended: vi.fn() }
    const feed = await createSubscriptionApi(wire.session).issues("default", handlers, {
      after: { incarnation: "inc-0", changeSeq: 3 },
    })
    expect(feed.head).toEqual(head)
    expect(feed.resumed).toBe(false)
    expect(wire.request).toHaveBeenCalledWith(
      ProductMethod.IssueSubscribe,
      { projectId: "default", after: { incarnation: "inc-0", changeSeq: 3 } },
      expect.anything(),
    )
    const frame = {
      subscriptionId: "7",
      after: head,
      cursor: { ...head, changeSeq: 14 },
      issues: [card("1", 12), card("2", 14)],
    }
    wire.emit(ProductEvent.IssueChanged, frame)
    expect(handlers.changes).toHaveBeenCalledExactlyOnceWith({
      after: frame.after,
      cursor: frame.cursor,
      issues: frame.issues,
    })
    await feed.close()
    expect(wire.request).toHaveBeenLastCalledWith(ProductMethod.IssueUnsubscribe, {
      subscriptionId: "7",
    })
  })

  it("keeps every frame that arrives before the open is answered, in order", async () => {
    const wire = port((method) => {
      if (method === ProductMethod.IssueSubscribe) {
        for (const seq of [11, 12]) {
          wire.emit(ProductEvent.IssueChanged, {
            subscriptionId: "7",
            after: { ...head, changeSeq: seq - 1 },
            cursor: { ...head, changeSeq: seq },
            issues: [card("1", seq)],
          })
        }
      }
      return subscribed
    })
    const handlers = { changes: vi.fn(), ended: vi.fn() }
    await createSubscriptionApi(wire.session).issues("default", handlers)
    expect(handlers.changes.mock.calls.map(([frame]) => frame.cursor.changeSeq)).toEqual([
      11, 12,
    ])
  })

  for (const [what, frame] of [
    [
      "falling numbers",
      {
        after: head,
        cursor: { ...head, changeSeq: 12 },
        issues: [card("1", 12), card("2", 11)],
      },
    ],
    [
      "a cursor that is not the highest",
      { after: head, cursor: { ...head, changeSeq: 13 }, issues: [card("1", 12)] },
    ],
    ["a number not past after", { after: head, cursor: head, issues: [card("1", 10)] }],
    [
      "another incarnation",
      {
        after: head,
        cursor: { incarnation: "inc-2", changeSeq: 12 },
        issues: [card("1", 12)],
      },
    ],
    ["no issues", { after: head, cursor: { ...head, changeSeq: 12 }, issues: [] }],
  ] as const) {
    it(`ends the feed invalid_frame on ${what}`, async () => {
      const wire = port(() => subscribed)
      const handlers = { changes: vi.fn(), ended: vi.fn() }
      await createSubscriptionApi(wire.session).issues("default", handlers)
      wire.emit(ProductEvent.IssueChanged, { subscriptionId: "7", ...frame })
      expect(handlers.changes).not.toHaveBeenCalled()
      expect(handlers.ended).toHaveBeenCalledExactlyOnceWith({ reason: "invalid_frame" })
    })
  }

  it("says a refused end with its code, and a lost connection as disconnected", async () => {
    const wire = port((method, params) =>
      method === ProductMethod.IssueSubscribe
        ? {
            ...subscribed,
            subscriptionId:
              (params as { projectId: string }).projectId === "default" ? "7" : "8",
          }
        : {},
    )
    const api = createSubscriptionApi(wire.session)
    const first = { changes: vi.fn(), ended: vi.fn() }
    const second = { changes: vi.fn(), ended: vi.fn() }
    await api.issues("default", first)
    await api.issues("ch_two", second)
    wire.emit(ProductEvent.IssueSubscriptionEnded, {
      subscriptionId: "7",
      reason: "refused",
      code: "issue_not_permitted",
    })
    expect(first.ended).toHaveBeenCalledExactlyOnceWith({
      reason: "refused",
      code: "issue_not_permitted",
    })
    wire.state({ status: "reconnecting" } as ConnectionState)
    expect(second.ended).toHaveBeenCalledExactlyOnceWith({ reason: "disconnected" })
  })

  it("opens every project with no project id and hands its counts over", async () => {
    const wire = port(() => subscribed)
    const handlers = { changes: vi.fn(), counts: vi.fn(), ended: vi.fn() }
    await createSubscriptionApi(wire.session).issues(null, handlers)
    expect(wire.request).toHaveBeenCalledWith(
      ProductMethod.IssueSubscribe,
      {},
      expect.anything(),
    )
    const projects = [
      { projectId: "default", open: 3 },
      { projectId: "ch_twotwotwot", open: 0 },
    ]
    wire.emit(ProductEvent.IssueCounts, { subscriptionId: "7", projects })
    expect(handlers.counts).toHaveBeenCalledExactlyOnceWith({ projects })
    expect(handlers.ended).not.toHaveBeenCalled()
  })

  it("takes counts of as many projects as the schema allows, and ends on one more", async () => {
    const wire = port(() => subscribed)
    const handlers = { changes: vi.fn(), counts: vi.fn(), ended: vi.fn() }
    await createSubscriptionApi(wire.session).issues(null, handlers)
    const projects = (length: number) =>
      Array.from({ length }, (_, at) => ({
        projectId: `ch_${Array.from({ length: 10 }, (_, place) =>
          String.fromCharCode(97 + (Math.floor(at / 26 ** (9 - place)) % 26)),
        ).join("")}`,
        open: 1,
      }))
    wire.emit(ProductEvent.IssueCounts, {
      subscriptionId: "7",
      projects: projects(maxIssueCountsProjects),
    })
    expect(handlers.counts).toHaveBeenCalledOnce()
    expect(handlers.ended).not.toHaveBeenCalled()
    wire.emit(ProductEvent.IssueCounts, {
      subscriptionId: "7",
      projects: projects(maxIssueCountsProjects + 1),
    })
    expect(handlers.counts).toHaveBeenCalledOnce()
    expect(handlers.ended).toHaveBeenCalledExactlyOnceWith({ reason: "invalid_frame" })
  })

  it("ends the feed invalid_frame on counts that name a project twice", async () => {
    const wire = port(() => subscribed)
    const handlers = { changes: vi.fn(), counts: vi.fn(), ended: vi.fn() }
    await createSubscriptionApi(wire.session).issues(null, handlers)
    wire.emit(ProductEvent.IssueCounts, {
      subscriptionId: "7",
      projects: [
        { projectId: "default", open: 3 },
        { projectId: "default", open: 1 },
      ],
    })
    expect(handlers.counts).not.toHaveBeenCalled()
    expect(handlers.ended).toHaveBeenCalledExactlyOnceWith({ reason: "invalid_frame" })
  })
})

describe("issue API", () => {
  it("opts into a versioned provider page and preserves native workflow", async () => {
    const params = { projectId: "default", providerSourceVersion: 1 }
    const issue = {
      issueId: "iss_a",
      title: "Example",
      status: "review",
      native: "Second reader",
      labels: ["sev-2"],
    }
    const providerBoard = { sourceVersion: 1, more: true, issues: [issue] }
    const wire = port((method) =>
      method === ProductMethod.IssueSync
        ? { status: { state: "off", sourceVersion: 1 } }
        : { head, more: false, issues: [], providerBoard },
    )
    const api = createIssueApi(wire.session)
    await api.sync("default", 1)
    expect(wire.request).toHaveBeenCalledWith(ProductMethod.IssueSync, params)
    expect((await api.list(params)).providerBoard).toEqual(providerBoard)
    issue.status = "unsupported"
    await expect(api.list(params)).rejects.toThrow(TypeError)
  })

  it("returns only requested summaries for the pinned provider issue", async () => {
    const params = {
      projectId: "default",
      providerSourceVersion: 1,
      providerReviewsFor: "iss_a",
    }
    const review = {
      title: "Release",
      lifecycle: "open",
      revisionCount: 2,
      snapshotId: "opaque-1",
      revisions: [
        {
          files: [
            {
              path: "notes",
              originNumber: 1,
              uploaded: true,
              patch: "-a\n+b",
              discussions: [
                { side: "after", line: 1, resolved: false, comments: ["Read this"] },
              ],
            },
          ],
        },
        { files: [] },
      ],
    }
    const issue = {
      issueId: "iss_a",
      title: "Example",
      status: "review",
      native: "Reading",
      labels: [],
      reviews: [review] as unknown[],
    }
    const providerBoard = { sourceVersion: 1, more: false, issues: [issue] }
    const wire = port(() => ({ head, more: false, issues: [], providerBoard }))
    const api = createIssueApi(wire.session)
    expect((await api.list(params)).providerBoard).toEqual(providerBoard)
    expect(wire.request).toHaveBeenCalledWith(ProductMethod.IssueList, params)
    await expect(api.list({ ...params, providerReviewsFor: "iss_b" })).rejects.toThrow(
      TypeError,
    )
    await expect(api.list({ ...params, providerSourceVersion: 2 })).rejects.toThrow(
      TypeError,
    )
    await expect(
      api.list({ projectId: "default", providerSourceVersion: 1 }),
    ).rejects.toThrow(TypeError)
    const { snapshotId: _snapshotId, revisions, ...summary } = review
    issue.reviews = [summary]
    expect((await api.list(params)).providerBoard).toEqual(providerBoard)
    issue.reviews = [{ ...summary, revisions }]
    await expect(api.list(params)).rejects.toThrow(TypeError)
    issue.reviews = [review]
    review.revisionCount = 1
    await expect(api.list(params)).rejects.toThrow(TypeError)
    review.revisionCount = 2
    review.lifecycle = "invalid"
    await expect(api.list(params)).rejects.toThrow(TypeError)
    issue.reviews = []
    await expect(api.list(params)).rejects.toThrow(TypeError)
  })

  it("returns the discussion only on the opened provider issue", async () => {
    const params = {
      projectId: "default",
      providerSourceVersion: 1,
      providerDiscussionFor: "iss_a",
    }
    const issue = {
      issueId: "iss_a",
      title: "Example",
      status: "review",
      native: "Reading",
      labels: [],
      discussion: { body: "Steps", comments: [{ author: "reader", body: "**Seen**" }] },
    } as Record<string, unknown>
    const other = { ...issue, issueId: "iss_b", discussion: undefined }
    const providerBoard = { sourceVersion: 1, more: false, issues: [issue, other] }
    const api = createIssueApi(
      port(() => ({ head, more: false, issues: [], providerBoard })).session,
    )
    expect((await api.list(params)).providerBoard).toEqual(providerBoard)
    await expect(api.list({ ...params, providerDiscussionFor: "iss_b" })).rejects.toThrow(
      TypeError,
    )
    issue.discussion = { body: "Steps", comments: [] }
    expect(
      (await api.list(params)).providerBoard?.issues[0]?.discussion?.comments,
    ).toEqual([])
    delete issue.discussion
    await expect(api.list(params)).rejects.toThrow(TypeError)
  })

  it("pages on the subscription and never retries a write", async () => {
    const calls: string[] = []
    const wire = port((method) => {
      calls.push(method)
      if (method === ProductMethod.IssuePage)
        return { issues: [card("1", 3)], complete: false, cursor: { number: 1 } }
      throw new NessaRpcError("issue_stale", "stale")
    })
    const api = createIssueApi(wire.session)
    const page = await api.page("7", { cursor: { number: 0 + 1 }, closedSince: 5 })
    expect(page.cursor).toEqual({ number: 1 })
    expect(wire.request).toHaveBeenCalledWith(ProductMethod.IssuePage, {
      subscriptionId: "7",
      cursor: { number: 1 },
      closedSince: 5,
    })
    await api.page("7", { parent: "iss_1" })
    expect(wire.request).toHaveBeenLastCalledWith(ProductMethod.IssuePage, {
      subscriptionId: "7",
      parent: "iss_1",
    })
    const refused = await api
      .setStatus({ issue: "1", version: 1, action: "park" })
      .catch((error: unknown) => error)
    expect(issueRefusal(refused)).toBe("issue_stale")
    expect(issueRefusal(new Error("gone"))).toBeUndefined()
    expect(calls.filter((m) => m === ProductMethod.IssueSetStatus)).toHaveLength(1)
  })

  it("refuses a page that is not complete and has no cursor", async () => {
    const wire = port(() => ({ issues: [], complete: false }))
    await expect(createIssueApi(wire.session).page("7")).rejects.toThrow(TypeError)
  })

  it("reports the selected provider with sync off and no provider metadata", async () => {
    const answer = {
      projectId: "default",
      source: { kind: "provider", state: "armed" },
      sync: { state: "off", sourceVersion: 1 },
    }
    const api = createIssueApi(port(() => answer).session)
    await expect(
      api.setSource({
        projectId: "default",
        source: { kind: "provider", providerId: "qa-1" },
        sourceVersion: 0,
      }),
    ).resolves.toEqual(answer)
    for (const bad of [
      { ...answer, source: { ...answer.source, scope: "other" } },
      { ...answer, source: { ...answer.source, repository: "owner/repo" } },
      { ...answer, source: { ...answer.source, repositoryId: 1 } },
      { ...answer, sync: { ...answer.sync, state: "syncing" } },
    ]) {
      await expect(
        createIssueApi(port(() => bad).session).readSource("default"),
      ).rejects.toThrow(TypeError)
    }
  })

  it("refuses a source answer whose sync has no source version", async () => {
    const answer = (sync: object) => ({
      projectId: "default",
      source: { kind: "nessa", state: "armed" },
      sync,
    })
    const good = port(() => answer({ state: "off", sourceVersion: 2 }))
    await expect(
      createIssueApi(good.session).readSource("default"),
    ).resolves.toMatchObject({
      sync: { sourceVersion: 2 },
    })
    const missing = port(() => answer({ state: "off" }))
    await expect(createIssueApi(missing.session).readSource("default")).rejects.toThrow(
      TypeError,
    )
    const none = port(() => ({
      projectId: "default",
      source: { kind: "nessa", state: "armed" },
    }))
    await expect(
      createIssueApi(none.session).setSource({
        projectId: "default",
        source: { kind: "nessa" },
        sourceVersion: 1,
      }),
    ).rejects.toThrow(TypeError)
  })

  it("hands over source changes, the one that came with the answer last", async () => {
    const source = (kind: "nessa" | "github", sourceVersion: number) => ({
      subscriptionId: "7",
      projectId: "default",
      source: {
        kind,
        state: "armed",
        ...(kind === "github" ? { repository: "o/r" } : {}),
      },
      sync: { state: "idle", sourceVersion },
    })
    const wire: ReturnType<typeof port> = port((method) => {
      if (method === ProductMethod.IssueSubscribe) {
        wire.emit(ProductEvent.IssueSourceChanged, source("nessa", 1))
        wire.emit(ProductEvent.IssueSourceChanged, source("github", 2))
      }
      return subscribed
    })
    const handlers = { changes: vi.fn(), ended: vi.fn(), sourceChanged: vi.fn() }
    await createSubscriptionApi(wire.session).issues("default", handlers)
    expect(handlers.sourceChanged).toHaveBeenCalledExactlyOnceWith({
      projectId: "default",
      source: { kind: "github", state: "armed", repository: "o/r" },
      sync: { state: "idle", sourceVersion: 2 },
    })
    wire.emit(ProductEvent.IssueSourceChanged, source("nessa", 3))
    expect(handlers.sourceChanged).toHaveBeenCalledTimes(2)
    expect(handlers.changes).not.toHaveBeenCalled()
  })

  it("ends a feed whose source frame is malformed", async () => {
    const wire = port(() => subscribed)
    const handlers = { changes: vi.fn(), ended: vi.fn(), sourceChanged: vi.fn() }
    await createSubscriptionApi(wire.session).issues("default", handlers)
    wire.emit(ProductEvent.IssueSourceChanged, {
      subscriptionId: "7",
      projectId: "default",
      source: { kind: "linear", state: "armed" },
      sync: { state: "idle", sourceVersion: 1 },
    })
    expect(handlers.sourceChanged).not.toHaveBeenCalled()
    expect(handlers.ended).toHaveBeenCalledWith({ reason: "invalid_frame" })
  })

  it("hands over GitHub change notices beside source frames", async () => {
    const wire = port(() => subscribed)
    const handlers = {
      changes: vi.fn(),
      ended: vi.fn(),
      sourceChanged: vi.fn(),
      githubChanged: vi.fn(),
    }
    await createSubscriptionApi(wire.session).issues("default", handlers)
    const issueId = `iss_${"a".repeat(32)}`
    wire.emit(ProductEvent.IssueGithubChanged, { subscriptionId: "7", issueId })
    wire.emit(ProductEvent.IssueGithubChanged, { subscriptionId: "7", issueId })
    expect(handlers.githubChanged).toHaveBeenCalledTimes(2)
    expect(handlers.githubChanged).toHaveBeenCalledWith({ issueId })
    expect(handlers.sourceChanged).not.toHaveBeenCalled()
    wire.emit(ProductEvent.IssueGithubChanged, { subscriptionId: "7" })
    expect(handlers.ended).toHaveBeenCalledWith({ reason: "invalid_frame" })
  })

  it("reads an issue's linked GitHub work and refuses a malformed answer", async () => {
    const answer = (roll: string) => ({
      issueId: `iss_${"a".repeat(32)}`,
      readAt: 5,
      fresh: true,
      truncated: false,
      issues: [{ reference: "o/r#1", title: "One", closed: false }],
      pullRequests: [
        {
          reference: "o/r#2",
          title: "Two",
          state: "open",
          roll,
          commits: 3,
          base: "main",
          reviewers: ["codex"],
          review: "approved",
          checks: [{ name: "Unit tests", state: "passed", seconds: 9 }],
          checksTruncated: false,
          checking: false,
        },
      ],
    })
    const asked: unknown[] = []
    const good = port((method, params) => {
      asked.push([method, params])
      return answer("passed")
    })
    await expect(
      createIssueApi(good.session).readGithub("12", "now"),
    ).resolves.toMatchObject({ pullRequests: [{ roll: "passed" }] })
    expect(asked).toEqual([
      [ProductMethod.IssueReadGithub, { issue: "12", refresh: "now" }],
    ])
    const bad = port(() => answer("green"))
    await expect(createIssueApi(bad.session).readGithub("12", "cached")).rejects.toThrow(
      TypeError,
    )
  })
})
