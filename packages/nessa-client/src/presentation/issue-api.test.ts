import { describe, expect, it, vi } from "vitest"
import { createIssueApi } from "./issue-api.js"
import { followed } from "./testing/followed.js"
import { issueRefusal } from "../application/issue-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import { ProductMethod, type IssueCard } from "../generated/product.js"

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
  const request = vi.fn(async (method: string, params: unknown) => reply(method, params))
  return { session: { request } satisfies RpcRequester, request }
}

const issueApi = (session: RpcRequester) => createIssueApi(session, followed().follower)

const source = {
  projectId: "default",
  source: { kind: "nessa", state: "armed" },
  sync: { state: "off", sourceVersion: 1 },
}

describe("following issues", () => {
  it("[FOLLOW-025|test|read-in-the-client] asks for what to follow and gives each task and fact", async () => {
    const { connection, follower } = followed()
    const what = {
      projectId: "default",
      owner: { kind: "person" as const, id: "someone" },
      closedSince: 5,
    }
    const issues = createIssueApi({ request: vi.fn() }, follower).follow(what)
    const first = issues.next()
    expect(connection.sends).toMatchObject([
      { method: "issue.follow", params: { followId: "f1", ...what } },
    ])
    const changes = [
      { issue: card("1", 3) },
      { source },
      { github: { reads: [{ issueId: card("1", 3).issueId, mark: 4 }] } },
      { counts: { projects: [{ projectId: "default", open: 1 }] } },
    ]
    changes.forEach((change, at) =>
      connection.say("changed", {
        followId: "f1",
        change,
        place: "p",
        ...(at === 0 ? { whole: true } : {}),
        ...(at < changes.length - 1 ? { more: true } : {}),
      }),
    )
    const given = [(await first).value, (await issues.next()).value]
    expect(given.map((step) => step?.start)).toEqual([true, false])
    expect(given.flatMap((step) => step?.changes)).toEqual(changes)
    await issues.return()
  })

  it("[FOLLOW-025|test|read-in-the-client] throws what it cannot read", async () => {
    const provider = { ...source, source: { kind: "provider", state: "pending" } }
    for (const change of [
      {},
      { source, counts: { projects: [] } },
      { source: provider },
      { source: { ...source, source: { kind: "linear", state: "armed" } } },
      { source: { ...source, sync: { state: "off" } } },
      { issue: { ...card("1", 3), changeSeq: -1 } },
      { github: { reads: [{ mark: 4 }] } },
      { more: true },
    ]) {
      const { connection, follower } = followed()
      const next = createIssueApi({ request: vi.fn() }, follower).follow().next()
      connection.say("changed", { followId: "f1", whole: true, place: "p", change })
      await expect(next, JSON.stringify(change)).rejects.toThrow()
    }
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
    const api = issueApi(wire.session)
    await api.sync("default", 1)
    expect(wire.request).toHaveBeenCalledWith(ProductMethod.IssueSync, params, {
      atLeastMs: 95_000,
    })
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
    const api = issueApi(wire.session)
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
    const api = issueApi(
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

  it("[FOLLOW-025|test|sub-tasks-in-the-client] reads a task's sub-tasks in pages, and refuses a page without a way on", async () => {
    const params = { issue: "1", cursor: { number: 1 } }
    const answer = { issues: [card("2", 3)], complete: false, cursor: { number: 2 } }
    const wire = port(() => answer)
    await expect(issueApi(wire.session).children(params)).resolves.toEqual(answer)
    expect(wire.request).toHaveBeenCalledWith(ProductMethod.IssueChildren, params)
    const stuck = port(() => ({ issues: [], complete: false }))
    await expect(issueApi(stuck.session).children({ issue: "1" })).rejects.toThrow(
      TypeError,
    )
  })

  it("never retries a write", async () => {
    const wire = port(() => {
      throw new NessaRpcError("issue_stale", "stale")
    })
    const refused = await issueApi(wire.session)
      .setStatus({ issue: "1", version: 1, action: "park" })
      .catch((error: unknown) => error)
    expect(issueRefusal(refused)).toBe("issue_stale")
    expect(issueRefusal(new Error("gone"))).toBeUndefined()
    expect(wire.request).toHaveBeenCalledOnce()
  })

  it("reports the selected provider with sync off and no provider metadata", async () => {
    const answer = {
      projectId: "default",
      source: { kind: "provider", state: "armed" },
      sync: { state: "off", sourceVersion: 1 },
    }
    const api = issueApi(port(() => answer).session)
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
        issueApi(port(() => bad).session).readSource("default"),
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
    await expect(issueApi(good.session).readSource("default")).resolves.toMatchObject({
      sync: { sourceVersion: 2 },
    })
    const missing = port(() => answer({ state: "off" }))
    await expect(issueApi(missing.session).readSource("default")).rejects.toThrow(
      TypeError,
    )
    const none = port(() => ({
      projectId: "default",
      source: { kind: "nessa", state: "armed" },
    }))
    await expect(
      issueApi(none.session).setSource({
        projectId: "default",
        source: { kind: "nessa" },
        sourceVersion: 1,
      }),
    ).rejects.toThrow(TypeError)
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
    await expect(issueApi(good.session).readGithub("12", "now")).resolves.toMatchObject({
      pullRequests: [{ roll: "passed" }],
    })
    expect(asked).toEqual([
      [ProductMethod.IssueReadGithub, { issue: "12", refresh: "now" }],
    ])
    const bad = port(() => answer("green"))
    await expect(issueApi(bad.session).readGithub("12", "cached")).rejects.toThrow(
      TypeError,
    )
  })
})
