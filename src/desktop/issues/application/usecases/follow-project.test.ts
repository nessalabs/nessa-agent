import { configureStore } from "@reduxjs/toolkit"
import { afterEach, describe, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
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
} from "../../adapters/store/issues-store"
import { followProject, settledAfter, type ProjectFollower } from "./follow-project"
import { moveCard } from "./move-card"
import { everyProject } from "../../model/feed-key"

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

function manualTimers() {
  const due: { ms: number; run: () => void; cancelled: boolean }[] = []
  return {
    waits: () => due.filter((wait) => !wait.cancelled).map((wait) => wait.ms),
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
    expect(store.getState().issues.copies.notices.default?.code).toBe(
      "issue_not_permitted",
    )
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
    expect(await moveCard(context, { issueId: "iss_1", to: "done" })).toEqual({
      made: "not-movable",
    })
    gateway.release()
    await sent
    await settle()
    expect(copy().pending).toEqual({})
    expect(copy().held.iss_1?.status).toBe("backlog")

    gateway.hold()
    const stale = moveCard(context, { issueId: "iss_2", to: "backlog" })
    gateway.touch("iss_2", { priority: "high" })
    gateway.release()
    await stale
    await settle()
    expect(copy().held.iss_2?.status).toBe("todo")
    expect(store.getState().issues.copies.notices.default?.code).toBe("issue_stale")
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
    expect(store.getState().issues.copies.notices.default?.code).toBe("invalid_request")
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

  it("spec_provider_014_source_order refreshes options after the feed and ignores an earlier reply", async () => {
    const base = seeded(0)
    const gateway = Object.create(base) as InMemoryIssues
    let send: Parameters<InMemoryIssues["follow"]>[1]["sourceChanged"]
    gateway.follow = (project, events, options) => {
      send = events.sourceChanged
      return base.follow(project, events, options)
    }
    let finish: (() => void) | undefined
    let reads = 0
    gateway.readSource = async (project) => {
      const first = ++reads === 1
      const answer = await base.readSource(project)
      if (first)
        await new Promise<void>((resolve) => {
          finish = resolve
        })
      return { ...answer, availableProvider: first ? "old" : "configured" }
    }
    const { store } = harness(gateway)
    await settle()
    send?.(await base.readSource("default"))
    await settle()
    expect(reads).toBe(2)
    finish?.()
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      availableProvider: "configured",
    })
  })

  it("follows a source change from the feed, and drops a read answered before it", async () => {
    const gateway = seeded(1)
    let release: (() => void) | undefined
    const slow = Object.create(gateway) as InMemoryIssues
    let reads = 0
    slow.readSource = (...args: Parameters<InMemoryIssues["readSource"]>) => {
      reads += 1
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
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({ version: 1 })
  })

  it("reads the source again on a reopened feed, so a change made while down is seen", async () => {
    const gateway = seeded(1)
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
    expect(store.getState().issues.copies.projects.default?.phase).toBe("live")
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

  it("keeps counts sent on a reopened feed before its open was answered", async () => {
    const gateway = seeded(1)
    const early = Object.create(gateway) as InMemoryIssues
    let opens = 0
    early.follow = (projectId, events, options) => {
      opens += 1
      if (opens === 1) return gateway.follow(projectId, events, options)
      events.counts?.({ projects: [{ projectId: "default", open: 9 }] })
      return gateway.follow(projectId, { ...events, counts: undefined }, options)
    }
    const every = everyProject("local")
    const { copy } = harness(early, every)
    await settle()
    expect(copy().counts).toEqual({ default: 1 })
    gateway.drop()
    await settle()
    expect(opens).toBe(2)
    expect(copy().phase).toBe("live")
    expect(copy().counts).toEqual({ default: 9 })
  })

  it("takes a fresh snapshot when a project it skipped is readable again", async () => {
    const gateway = seeded(1)
    const other = gateway.seed({ projectId: "ch_aaaaaaaaaa", title: "Elsewhere" })
    const { copy } = harness(gateway, everyProject("local"))
    await settle()
    expect(copy().held[other.issueId]?.title).toBe("Elsewhere")
    gateway.revoke("ch_aaaaaaaaaa")
    gateway.touch(other.issueId, { title: "Renamed while hidden" })
    const mine = Object.values(copy().held).find((card) => card.projectId === "default")!
    gateway.touch(mine.issueId, { title: "Seen after it" })
    await settle()
    expect(copy().held[mine.issueId]?.title).toBe("Seen after it")
    expect(copy().counts).toEqual({ default: 1 })
    gateway.grant("ch_aaaaaaaaaa")
    await settle(60)
    expect(copy().phase).toBe("live")
    expect(copy().held[other.issueId]?.title).toBe("Renamed while hidden")
    expect(copy().counts).toEqual({ default: 1, ch_aaaaaaaaaa: 1 })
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
    gateway.lag("default")
    await settle()
    expect(copy().phase).toBe("down")
    expect(copy().pending.iss_2).toBeDefined()
    ends[0]?.({ reason: "disconnected" })
    expect(copy().pending.iss_2).toBeDefined()
  })
})

describe("an issue's sub-issue rows", () => {
  const day = 24 * 60 * 60 * 1000
  const base = 1_700_000_000_000

  function family() {
    let at = base - 40 * day
    const gateway = inMemoryIssues({ now: () => at })
    const parent = gateway.seed({ projectId: "default", title: "Parent" })
    const old = gateway.seed({
      projectId: "default",
      title: "Closed long ago",
      status: "done",
      parentId: parent.issueId,
    })
    at = base
    const open = gateway.seed({
      projectId: "default",
      title: "Open child",
      parentId: parent.issueId,
    })
    const other = gateway.seed({ projectId: "default", title: "Elsewhere" })
    return { gateway, parent, old, open, other }
  }

  const childIds = (copy: ReturnType<typeof selectProjectCopy>, parent: string) =>
    Object.values(copy.held)
      .filter((card) => card.parentId === parent)
      .map((card) => card.issueId)
      .sort()

  it("reads the children the board never paged, and keeps them off the board", async () => {
    const { gateway, parent, old, open } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    expect(Object.hasOwn(copy().held, old.issueId)).toBe(false)
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    expect(copy().children[parent.issueId]?.phase).toBe("complete")
    expect(childIds(copy(), parent.issueId)).toEqual([old.issueId, open.issueId].sort())
    expect(copy().offBoard).toEqual({ [old.issueId]: true })
    expect(copy().held[parent.issueId]?.doneChildren).toBe(1)
  })

  it("moves the tally and the rows with the feed, and puts a reopened child back on the board", async () => {
    const { gateway, parent, old, open, other } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    gateway.touch(open.issueId, { status: "done" })
    gateway.touch(other.issueId, { parentId: parent.issueId })
    gateway.touch(old.issueId, { status: "todo" })
    await settle()
    expect(copy().held[parent.issueId]?.doneChildren).toBe(1)
    expect(copy().held[parent.issueId]?.childCount).toBe(3)
    expect(childIds(copy(), parent.issueId)).toHaveLength(3)
    expect(copy().offBoard).toEqual({})
    gateway.touch(other.issueId, { parentId: undefined })
    await settle()
    expect(childIds(copy(), parent.issueId)).toEqual([old.issueId, open.issueId].sort())
  })

  it("drops an answer for an earlier open, and reads again at a new epoch", async () => {
    const { gateway, parent } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    gateway.hold()
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    const first = copy().children[parent.issueId]?.epoch
    expect(copy().children[parent.issueId]?.phase).toBe("reading")
    store.dispatch(
      issuesActions.detailClosed({ project: "default", issueId: parent.issueId }),
    )
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    const second = copy().children[parent.issueId]?.epoch
    expect(second).toBeGreaterThan(first ?? 0)
    follower.look()
    await settle()
    const pages = gateway.calls.filter((call) => call === "page").length
    gateway.release()
    await settle()
    expect(copy().children[parent.issueId]).toEqual({ epoch: second, phase: "complete" })
    expect(gateway.calls.filter((call) => call === "page").length).toBe(pages)
  })

  it("pages the children again after a reload, since the swap drops cards held off the board", async () => {
    const { gateway, parent, old } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    expect(Object.hasOwn(copy().held, old.issueId)).toBe(true)
    gateway.restore()
    await settle(60)
    expect(copy().phase).toBe("live")
    expect(copy().children[parent.issueId]?.phase).toBe("complete")
    expect(Object.hasOwn(copy().held, old.issueId)).toBe(true)
    expect(copy().offBoard).toEqual({ [old.issueId]: true })
  })

  it("drops a child page answered after its feed closed, and reads the rows on the next feed", async () => {
    const { gateway, parent, old } = family()
    const clock = manualTimers()
    const { store, copy, follower } = harness(gateway, "default", clock.timers)
    await settle()
    const page = gateway.page.bind(gateway)
    const late: (() => void)[] = []
    gateway.page = (id, options) =>
      options.parent && late.length === 0
        ? new Promise((_, refuse) =>
            late.push(() => refuse(new NessaRpcError("unknown_subscription", "ended"))),
          )
        : page(id, options)
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    expect(copy().children[parent.issueId]?.phase).toBe("reading")
    gateway.drop()
    await settle()
    late[0]?.()
    await settle()
    expect(copy().children[parent.issueId]?.phase).not.toBe("refused")
    for (let round = 0; round < 5; round += 1) {
      clock.runDue()
      await settle()
    }
    expect(copy().phase).toBe("live")
    expect(copy().children[parent.issueId]?.phase).toBe("complete")
    expect(Object.hasOwn(copy().held, old.issueId)).toBe(true)
  })

  it("does not read again the children of a parent refused for good", async () => {
    const { gateway, parent } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    const page = gateway.page.bind(gateway)
    gateway.page = (id, options) =>
      options.parent
        ? Promise.reject(new NessaRpcError("issue_not_found", "gone"))
        : page(id, options)
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    expect(copy().children[parent.issueId]?.phase).toBe("refused")
    expect(copy().phase).toBe("live")
  })
})

describe("another owner's project board, shared with the person", () => {
  it("opens again from nothing once a new follower starts after access comes back, and only then", async () => {
    const gateway = seeded(2)
    const project = "default"
    const store = configureStore({ reducer: { issues: issuesReducer } })
    const copy = () => selectProjectCopy(store.getState(), project)
    const start = (reopensEnded: boolean) => {
      const follower = followProject({
        project,
        gateway,
        timers,
        copy,
        events: issuesEvents(store.dispatch),
        reopensEnded,
      })
      followers.push(follower)
      return follower
    }
    const first = start(true)
    await settle()
    gateway.revoke(project)
    await settle()
    expect(copy().phase).toBe("ended")
    expect(store.getState().issues.copies.notices[project]?.code).toBe(
      "issue_not_permitted",
    )
    const endedFeed = copy().feed
    first.stop()
    const still = start(true)
    await settle()
    expect(copy().phase).toBe("ended")
    expect(gateway.calls.filter((c) => c === "subscribe")).toHaveLength(2)
    still.stop()
    gateway.grant(project)
    const owner = start(false)
    await settle()
    expect(copy().phase).toBe("ended")
    owner.stop()
    start(true)
    await settle()
    expect(copy().phase).toBe("live")
    expect(store.getState().issues.copies.notices[project]).toBeUndefined()
    expect(copy().feed).toBeGreaterThan(endedFeed)
    expect(Object.keys(copy().held)).toHaveLength(2)
  })
})

describe("another owner's board, reached through an issue shared with the person", () => {
  it("opens no feed, reads the open issue on start and again on refresh, and says when a read is refused", async () => {
    const gateway = seeded(1)
    const [card] = gateway.issues("default")
    let follows = 0
    const follow = gateway.follow.bind(gateway)
    gateway.follow = (...args: Parameters<typeof follow>) => {
      follows += 1
      return follow(...args)
    }
    let reads = 0
    const read = gateway.read.bind(gateway)
    let refuse = false
    gateway.read = (...args: Parameters<typeof read>) => {
      reads += 1
      return refuse ? Promise.reject(new NessaRpcError("forbidden", "no")) : read(...args)
    }
    const project = "shared:person:p1@local"
    const store = configureStore({ reducer: { issues: issuesReducer } })
    const copy = () => selectProjectCopy(store.getState(), project)
    store.dispatch(issuesActions.detailOpened({ project, issueId: card!.issueId }))
    const refusals: string[] = []
    const follower = followProject({
      project,
      gateway,
      timers,
      copy,
      events: issuesEvents(store.dispatch),
      feed: false,
      refused: (issueId) => refusals.push(issueId),
    })
    followers.push(follower)
    await settle()
    expect(follows).toBe(0)
    expect(reads).toBe(1)
    expect(copy().held[card!.issueId]?.title).toBe(card!.title)
    expect(copy().details[card!.issueId]?.data).toBeDefined()
    follower.look()
    await settle()
    expect(reads).toBe(1)
    follower.refresh()
    await settle()
    expect(reads).toBe(2)
    refuse = true
    follower.refresh()
    await settle()
    expect(refusals).toEqual([card!.issueId])
    expect(copy().details[card!.issueId]?.data).toBeDefined()
    const refusedAt = reads
    follower.reread()
    await settle()
    expect(reads).toBe(refusedAt)
    refuse = false
    follower.refresh()
    await settle()
    expect(reads).toBe(refusedAt + 1)
    follower.reread()
    await settle()
    expect(reads).toBe(refusedAt + 2)
  })
})
