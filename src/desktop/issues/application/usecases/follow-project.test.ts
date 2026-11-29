/**
 * The feed follower against the in-memory store, through the real slice: the
 * orderings the browser fixture `issues-feed.mjs` drives, asserted on the end
 * state, with nothing left running.
 */
import { configureStore } from "@reduxjs/toolkit"
import { afterEach, describe, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client"
import {
  inMemoryIssues,
  type InMemoryIssues,
} from "../../adapters/in-memory/in-memory-issues"
import {
  issuesActions,
  issuesEvents,
  issuesReducer,
  selectProjectCopy,
} from "../../adapters/store/issues-slice"
import { followProject, type ProjectFollower } from "./follow-project"
import { moveCard } from "./move-card"

const settle = async (rounds = 20) => {
  for (let i = 0; i < rounds; i += 1) await new Promise((done) => setTimeout(done, 0))
}

const timers = {
  after: (_ms: number, run: () => void) => {
    const timer = setTimeout(run, 0)
    return () => clearTimeout(timer)
  },
  now: () => 1_700_000_000_000,
}

const followers: ProjectFollower[] = []
afterEach(() => {
  for (const follower of followers.splice(0)) follower.stop()
})

function harness(gateway: InMemoryIssues, project = "default", projectId = "default") {
  const store = configureStore({ reducer: { issues: issuesReducer } })
  const copy = () => selectProjectCopy(store.getState(), project)
  const follower = followProject({
    project,
    projectId,
    gateway,
    timers,
    copy,
    events: issuesEvents(store.dispatch),
  })
  followers.push(follower)
  return { store, copy, follower }
}

function seeded(count = 3) {
  const gateway = inMemoryIssues()
  for (let i = 1; i <= count; i += 1)
    gateway.seed({ projectId: "default", title: `Issue ${i}` })
  return gateway
}

describe("following a project's issues", () => {
  it("pages to live, and shows a change made during paging once", async () => {
    const gateway = seeded(300)
    const { copy } = harness(gateway)
    await settle(2)
    gateway.touch("iss_1", { title: "Renamed while paging" })
    await settle()
    expect(copy().phase).toBe("live")
    expect(Object.keys(copy().held)).toHaveLength(300)
    expect(copy().held.iss_1?.title).toBe("Renamed while paging")
    expect(gateway.calls.filter((c) => c === "page")).toHaveLength(2)
  })

  it("resumes paging after lagging without starting over", async () => {
    const gateway = seeded(300)
    const { copy } = harness(gateway)
    // The first page lands, then the feed lags before the second.
    await settle(3)
    gateway.lag("default")
    await settle()
    expect(copy().phase).toBe("live")
    expect(Object.keys(copy().held)).toHaveLength(300)
    expect(gateway.calls.filter((c) => c === "subscribe")).toHaveLength(2)
  })

  it("replaces the copy when the store was restored, never painting empty", async () => {
    const gateway = seeded(3)
    const { copy, store } = harness(gateway)
    await settle()
    const painted: number[] = []
    const unsubscribe = store.subscribe(() =>
      painted.push(Object.keys(copy().held).length),
    )
    gateway.restore((issue) => issue.issueId !== "iss_2")
    await settle()
    unsubscribe()
    expect(copy().phase).toBe("live")
    expect(Object.keys(copy().held).sort()).toEqual(["iss_1", "iss_3"])
    expect(copy().incarnation).toBe("inc-2")
    expect(Math.min(...painted)).toBeGreaterThan(0)
  })

  it("takes the board off screen when access is revoked, and does not reopen", async () => {
    const gateway = seeded(3)
    const { copy, store } = harness(gateway)
    await settle()
    gateway.revoke("default")
    await settle()
    expect(copy().phase).toBe("ended")
    expect(copy().held).toEqual({})
    expect(store.getState().issues.notices.default?.code).toBe("issue_not_permitted")
    expect(gateway.calls.filter((c) => c === "subscribe")).toHaveLength(1)
  })

  it("keeps an open peek current when a comment comes in", async () => {
    const gateway = seeded(2)
    const { copy, store, follower } = harness(gateway)
    await settle()
    store.dispatch(issuesActions.detailOpened({ project: "default", issueId: "iss_1" }))
    follower.look()
    await settle()
    expect(copy().details.iss_1?.data?.entries).toHaveLength(1)
    gateway.touch("iss_1", { comment: "Plan: model it first." })
    await settle()
    const entries = copy().details.iss_1?.data?.entries ?? []
    expect(entries.at(-1)?.body).toBe("Plan: model it first.")
    expect(copy().held.iss_1?.entryCount).toBe(2)
  })

  it("a move shows at once, stays after its answer, and a refused one returns", async () => {
    const gateway = seeded(2)
    const { copy, store } = harness(gateway)
    await settle()
    let ids = 0
    const context = {
      project: "default",
      gateway,
      copy,
      events: issuesEvents(store.dispatch),
      newId: () => `r${++ids}`,
      tracked: false,
    }
    gateway.hold()
    const sent = moveCard(context, { issueId: "iss_1", to: "backlog" })
    expect(copy().pending.iss_1?.to).toBe("backlog")
    // The same card cannot be moved again while its move waits.
    expect(await moveCard(context, { issueId: "iss_1", to: "done" })).toBe("not-movable")
    gateway.release()
    await sent
    await settle()
    expect(copy().pending).toEqual({})
    expect(copy().held.iss_1?.status).toBe("backlog")

    // Someone else changes the card; a move from the old version is refused and goes back.
    gateway.hold()
    const stale = moveCard(context, { issueId: "iss_2", to: "backlog" })
    gateway.touch("iss_2", { priority: "high" })
    gateway.release()
    await stale
    await settle()
    expect(copy().held.iss_2?.status).toBe("todo")
    expect(store.getState().issues.notices.default?.code).toBe("issue_stale")
    expect(gateway.calls.filter((c) => c.startsWith("setStatus"))).toHaveLength(2)
  })

  it("a lost move goes back and is never sent again", async () => {
    const gateway = seeded(1)
    const { copy, store } = harness(gateway)
    await settle()
    gateway.hold()
    void moveCard(
      {
        project: "default",
        gateway,
        copy,
        events: issuesEvents(store.dispatch),
        newId: () => "r",
        tracked: false,
      },
      { issueId: "iss_1", to: "done" },
    )
    gateway.drop()
    await settle()
    expect(copy().pending).toEqual({})
    expect(gateway.calls.filter((c) => c.startsWith("setStatus"))).toHaveLength(1)
  })

  it("keeps two gateways' default projects apart", async () => {
    const first = seeded(2)
    const second = seeded(5)
    const a = harness(first, "default")
    const b = harness(second, "gw:box:default", "default")
    await settle()
    const state = b.store.getState()
    expect(Object.keys(a.copy().held)).toHaveLength(2)
    expect(Object.keys(selectProjectCopy(state, "gw:box:default").held)).toHaveLength(5)
  })

  it("does not ask again a subscribe refused for good, and does again one that may pass", async () => {
    for (const [code, asked] of [
      ["invalid_request", 1],
      ["issues_unavailable", 2],
    ] as const) {
      const gateway = seeded(2)
      let follows = 0
      const refusing = Object.create(gateway) as InMemoryIssues
      refusing.follow = (...args: Parameters<InMemoryIssues["follow"]>) => {
        follows += 1
        return follows === 1
          ? Promise.reject(new NessaRpcError(code, "refused"))
          : gateway.follow(...args)
      }
      const { copy } = harness(refusing)
      await settle()
      expect(follows).toBe(asked)
      expect(copy().phase).toBe(asked === 1 ? "ended" : "live")
    }
  })

  it("reads an open detail again after a failed read, with no frame to prompt it", async () => {
    const gateway = seeded(2)
    let reads = 0
    const flaky = Object.create(gateway) as InMemoryIssues
    flaky.read = (...args: Parameters<InMemoryIssues["read"]>) => {
      reads += 1
      return reads === 1 ? Promise.reject(new Error("lost")) : gateway.read(...args)
    }
    const { store, copy, follower } = harness(flaky)
    await settle()
    store.dispatch(issuesActions.detailOpened({ project: "default", issueId: "iss_1" }))
    follower.look()
    await settle()
    expect(reads).toBe(2)
    expect(copy().details.iss_1?.data).toBeDefined()
  })

  it("ends the feed on a page refused for good instead of asking again", async () => {
    const gateway = seeded(2)
    let pages = 0
    const refusing = Object.create(gateway) as InMemoryIssues
    refusing.page = () => {
      pages += 1
      return Promise.reject(new NessaRpcError("invalid_request", "bad cursor"))
    }
    const { copy, store } = harness(refusing)
    await settle()
    expect(pages).toBe(1)
    expect(copy().phase).toBe("ended")
    expect(store.getState().issues.notices.default?.code).toBe("invalid_request")
  })

  it("does not read again a detail refused for good", async () => {
    const gateway = seeded(2)
    let reads = 0
    const refusing = Object.create(gateway) as InMemoryIssues
    refusing.read = () => {
      reads += 1
      return Promise.reject(new NessaRpcError("issue_not_found", "gone"))
    }
    const { store, follower } = harness(refusing)
    await settle()
    store.dispatch(issuesActions.detailOpened({ project: "default", issueId: "iss_1" }))
    follower.look()
    await settle()
    follower.look()
    await settle()
    expect(reads).toBe(1)
  })

  it("reads the source once Live, again after a read that may pass", async () => {
    const gateway = seeded(1)
    let reads = 0
    const flaky = Object.create(gateway) as InMemoryIssues
    flaky.readSource = (...args: Parameters<InMemoryIssues["readSource"]>) => {
      reads += 1
      return reads === 1 ? Promise.reject(new Error("lost")) : gateway.readSource(...args)
    }
    const { store } = harness(flaky)
    await settle()
    expect(reads).toBe(2)
    expect(store.getState().issues.sources.default).toBe("nessa")
  })

  it("leaves the copy on screen but not Live once nothing follows it", async () => {
    const gateway = seeded(2)
    const { copy, follower } = harness(gateway)
    await settle()
    expect(copy().phase).toBe("live")
    follower.stop()
    expect(copy().phase).toBe("down")
    expect(Object.keys(copy().held)).toHaveLength(2)
  })
})
