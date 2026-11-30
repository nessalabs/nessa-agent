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
  selectProjectSource,
} from "../../adapters/store/issues-slice"
import {
  failureOf,
  followProject,
  settledAfter,
  sourceNotOffered,
  type ProjectFollower,
} from "./follow-project"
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

/** Timers that wait until the test runs them, recording each wait asked for. */
function manualTimers() {
  const due: { ms: number; run: () => void; cancelled: boolean }[] = []
  return {
    /** The waits asked for and still pending. */
    waits: () => due.filter((wait) => !wait.cancelled).map((wait) => wait.ms),
    /** Runs every wait asked for so far that is still pending, in order. */
    runDue() {
      for (const wait of due.splice(0)) if (!wait.cancelled) wait.run()
    },
    timers: {
      after(ms: number, run: () => void) {
        const wait = { ms, run, cancelled: false }
        due.push(wait)
        return () => {
          wait.cancelled = true
        }
      },
      now: () => 1_700_000_000_000,
    },
  }
}

function harness(
  gateway: InMemoryIssues,
  project = "default",
  clock: typeof timers = timers,
) {
  const store = configureStore({ reducer: { issues: issuesReducer } })
  const copy = () => selectProjectCopy(store.getState(), project)
  const follower = followProject({
    project,
    gateway,
    timers: clock,
    copy,
    events: issuesEvents(store.dispatch),
  })
  followers.push(follower)
  return { store, copy, follower }
}

function seeded(count = 3, project = "default") {
  const gateway = inMemoryIssues()
  for (let i = 1; i <= count; i += 1)
    gateway.seed({ projectId: project, title: `Issue ${i}` })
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

  it("pages with whole milliseconds when the clock has fractions", async () => {
    const gateway = seeded(3)
    const { copy } = harness(gateway, "default", {
      ...timers,
      now: () => 1_700_000_000_000.2,
    })
    await settle()
    expect(copy().phase).toBe("live")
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
    expect(await moveCard(context, { issueId: "iss_1", to: "done" })).toEqual({
      made: "not-movable",
    })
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
    const second = seeded(5, "gw:box:default")
    const a = harness(first, "default")
    const b = harness(second, "gw:box:default")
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

  it("says the store is unavailable while every subscribe is refused so", async () => {
    const gateway = seeded(2)
    const refusing = Object.create(gateway) as InMemoryIssues
    refusing.follow = () =>
      Promise.reject(new NessaRpcError("issues_unavailable", "refused"))
    const { copy } = harness(refusing)
    await settle()
    expect(copy().phase).toBe("down")
    expect(copy().downBecause).toBe("issues_unavailable")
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

  it("reads the source on the feed it opens, again after a read that may pass", async () => {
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
    expect(selectProjectSource(store.getState(), "default")).toEqual({
      kind: "nessa",
      version: 0,
      sync: { state: "off" },
    })
  })

  it("follows a source change from the feed, and drops a read answered before it", async () => {
    const gateway = seeded(1)
    let release: (() => void) | undefined
    const slow = Object.create(gateway) as InMemoryIssues
    let reads = 0
    slow.readSource = (...args: Parameters<InMemoryIssues["readSource"]>) => {
      reads += 1
      // The first read answers only after the source has moved on twice.
      if (reads > 1) return gateway.readSource(...args)
      const stale = gateway.readSource(...args)
      return new Promise((done) => {
        release = () => void stale.then(done)
      })
    }
    const { store } = harness(slow)
    await settle()
    await gateway.setSource({
      project: "default",
      source: { kind: "github", repository: "nessalabs/gateway" },
    })
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toEqual({
      kind: "github",
      repository: "nessalabs/gateway",
      version: 1,
      sync: { state: "idle" },
    })
    release?.()
    await settle()
    // The read went out before the frame: the frame's word stays.
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({ version: 1 })
  })

  it("reads the source again on a reopened feed, so a change made while down is seen", async () => {
    const gateway = seeded(1)
    // A gateway that never sends source frames: only reads can say the source.
    const quiet = Object.create(gateway) as InMemoryIssues
    quiet.follow = (projectId, events, options) =>
      gateway.follow(projectId, { changes: events.changes, ended: events.ended }, options)
    const { store } = harness(quiet)
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      kind: "nessa",
    })
    await gateway.setSource({
      project: "default",
      source: { kind: "github", repository: "nessalabs/gateway" },
    })
    gateway.drop()
    await settle()
    expect(store.getState().issues.projects.default?.phase).toBe("live")
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      kind: "github",
      version: 1,
    })
  })

  it("knows no source while a feed reopens: one seen on the last feed is not this one's", async () => {
    const gateway = seeded(1)
    const clock = manualTimers()
    const { store } = harness(gateway, "default", clock.timers)
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toBeDefined()
    gateway.drop()
    await settle()
    gateway.hold()
    clock.runDue()
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toBeUndefined()
    gateway.release()
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toBeDefined()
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

  it("waits longer each time a page gets no answer, and never at 0 ms twice", async () => {
    const gateway = seeded(2)
    const lost = Object.create(gateway) as InMemoryIssues
    lost.page = () => Promise.reject(new Error("lost"))
    const clock = manualTimers()
    const { copy } = harness(lost, "default", clock.timers)
    const asked: number[] = []
    for (let round = 0; round < 4; round += 1) {
      await settle()
      asked.push(...clock.waits())
      clock.runDue()
    }
    expect(asked).toEqual([0, 250, 1000, 2000])
    expect(copy().phase).toBe("down")
  })

  it("forgets the feed's failed tries only after it stays Live", async () => {
    const gateway = seeded(2)
    let pages = 0
    const flaky = Object.create(gateway) as InMemoryIssues
    flaky.page = (...args: Parameters<InMemoryIssues["page"]>) =>
      ++pages <= 2 ? Promise.reject(new Error("lost")) : gateway.page(...args)
    const clock = manualTimers()
    const { copy } = harness(flaky, "default", clock.timers)
    for (let round = 0; round < 5; round += 1) {
      await settle()
      if (copy().phase === "live") break
      clock.runDue()
    }
    expect(copy().phase).toBe("live")
    expect(clock.waits()).toEqual([settledAfter])
    // Live, but not for long: a drop now waits as a third failure in a row does.
    gateway.drop()
    await settle()
    expect(clock.waits()).toEqual([1000])
    clock.runDue()
    for (let round = 0; round < 3 && copy().phase !== "live"; round += 1) {
      await settle()
      clock.runDue()
    }
    await settle()
    expect(copy().phase).toBe("live")
    // Run only the settle wait, then drop: the feed starts over at 0 ms.
    clock.runDue()
    gateway.drop()
    await settle()
    expect(clock.waits()).toEqual([0])
  })

  it("drops what a feed it closed still sends", async () => {
    const gateway = seeded(2)
    const ends: ((end: { reason: "disconnected" }) => void)[] = []
    const tapped = Object.create(gateway) as InMemoryIssues
    tapped.follow = (projectId, events, options) => {
      ends.push((end) => events.ended(end))
      return gateway.follow(projectId, events, options)
    }
    const clock = manualTimers()
    const { copy, store } = harness(tapped, "default", clock.timers)
    await settle()
    store.dispatch(
      issuesActions.moveSent({
        project: "default",
        issueId: "iss_2",
        requestId: "r1",
        to: "backlog",
      }),
    )
    // The feed ends lagging: it is closed, and the move waits for its answer.
    gateway.lag("default")
    await settle()
    expect(copy().phase).toBe("down")
    expect(copy().pending.iss_2).toBeDefined()
    // The closed feed then says it was disconnected: nothing changes.
    ends[0]?.({ reason: "disconnected" })
    expect(copy().pending.iss_2).toBeDefined()
  })
})

describe("a source read the gateway has no method for", () => {
  it("keeps the issues in Nessa, and says nothing for any other refusal", () => {
    const kept = (code: string) =>
      sourceNotOffered(failureOf(new NessaRpcError(code, code)))
    expect(kept("unknown_method")).toMatchObject({ kind: "nessa", version: 0 })
    expect(kept("issues_not_offered")).toMatchObject({ kind: "nessa", version: 0 })
    expect(kept("not_found")).toBeUndefined()
    expect(kept("issues_unavailable")).toBeUndefined()
    expect(sourceNotOffered({ kind: "lost" })).toBeUndefined()
  })
})
