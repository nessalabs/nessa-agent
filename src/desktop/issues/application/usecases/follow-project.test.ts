import { configureStore } from "@reduxjs/toolkit"
import { afterEach, describe, expect, it } from "vitest"
import {
  CallFailed,
  FOLLOW_STEADY_MS,
  NessaRpcError,
  Refusal,
  type FollowState,
  type IssueCard,
} from "@nessa/client/internal"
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
import { followProject, type ProjectFollower } from "./follow-project"
import { moveCard } from "./move-card"
import { everyProject } from "../../model/feed-key"

const refusal = (code: string) =>
  new Refusal("issue.follow", code, "no", { message: code, listed: true })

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

const pause = (_ms: number, run: () => void) => {
  const timer = setTimeout(run, 0)
  return () => clearTimeout(timer)
}

function seeded(count = 3, project = "default") {
  const gateway = inMemoryIssues({ pause })
  for (let i = 1; i <= count; i += 1)
    gateway.seed({ projectId: project, title: `Issue ${i}` })
  return gateway
}

describe("following a project's issues", () => {
  it("[IFEED-014|test|shows-a-change-once] goes live with every task, and shows a change made meanwhile", async () => {
    const gateway = seeded(300)
    const { copy } = harness(gateway)
    await settle(1)
    gateway.touch("iss_1", { title: "Renamed while opening" })
    await settle()
    expect(copy().phase).toBe("live")
    expect(Object.keys(copy().held)).toHaveLength(300)
    expect(copy().held.iss_1?.title).toBe("Renamed while opening")
    expect(gateway.calls.filter((c) => c === "follow")).toHaveLength(1)
  })

  it("asks for closed tasks since a whole millisecond when the clock has fractions", async () => {
    const gateway = seeded(3)
    const { copy } = harness(gateway, "default", {
      ...timers,
      now: () => 1_700_000_000_000.2,
    })
    await settle()
    expect(copy().phase).toBe("live")
  })

  it("[IFEED-014|test|goes-on-after-a-cut] goes on where it was after a cut, without taking anything off screen", async () => {
    const gateway = seeded(300)
    const { copy, store } = harness(gateway)
    await settle()
    const painted = new Set<number>()
    const starts: string[] = []
    const stop = store.subscribe(() => painted.add(Object.keys(copy().held).length))
    for (const cut of [() => gateway.lag("default"), () => gateway.drop()]) {
      cut()
      starts.push(copy().phase)
      gateway.touch("iss_1", { title: "Renamed while away" })
      await settle()
      expect(copy().phase).toBe("live")
    }
    stop()
    expect(starts).toEqual(["down", "down"])
    expect([...painted]).toEqual([300])
    expect(copy().held.iss_1?.title).toBe("Renamed while away")
  })

  it("[IFEED-014|test|a-restored-store] replaces the copy when the store was restored, never painting empty", async () => {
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
    expect(Math.min(...painted)).toBeGreaterThan(0)
  })

  it("[IFEED-011|test|access-revoked] takes the board off screen when access is revoked, and does not reopen", async () => {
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
    expect(gateway.calls.filter((c) => c === "follow")).toHaveLength(1)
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

  it("[IFEED-015|test|asks-again-only-when-it-may-pass] does not follow again after a refusal for good, and does after one that may pass", async () => {
    for (const [thrown, asked] of [
      [refusal("issue_not_permitted"), 1],
      [refusal("not_supported"), 1],
      [new CallFailed("issue.follow", "too_large", "no"), 1],
      [refusal("follow_limit_reached"), 2],
      [refusal("temporarily_unavailable"), 2],
      [new CallFailed("issue.follow", "not_connected", "no"), 2],
      [new Error("the client closed"), 2],
    ] as const) {
      const gateway = seeded(2)
      let follows = 0
      const refusing = Object.create(gateway) as InMemoryIssues
      refusing.follow = (...args: Parameters<InMemoryIssues["follow"]>) => {
        follows += 1
        if (follows === 1) throw thrown
        return gateway.follow(...args)
      }
      const { copy } = harness(refusing)
      await settle()
      expect(follows).toBe(asked)
      expect(copy().phase).toBe(asked === 1 ? "ended" : "live")
    }
  })

  it("[IFEED-010|test|says-why-it-waits] says that the store is unavailable until it is live again, also at each try", async () => {
    const gateway = seeded(2)
    let tell: ((state: FollowState, code?: string) => void) | undefined
    const waiting = Object.create(gateway) as InMemoryIssues
    waiting.follow = async function* (_project, { onState }) {
      tell = onState
      await new Promise(() => undefined)
      yield { start: true, changes: [] }
    }
    const { copy } = harness(waiting)
    await settle()
    const seen = (
      ["waiting", "catching up", "waiting", "catching up", "live"] as const
    ).map((state, at) => {
      tell?.(state, at === 0 ? "temporarily_unavailable" : undefined)
      return [copy().phase, copy().downBecause]
    })
    expect(seen).toEqual([
      ["down", "temporarily_unavailable"],
      ["catchingUp", "temporarily_unavailable"],
      ["down", undefined],
      ["catchingUp", undefined],
      ["live", undefined],
    ])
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

  it("spec_provider_014_source_order takes the source the follow told last, with the provider on offer", async () => {
    const base = seeded(0)
    const gateway = Object.create(base) as InMemoryIssues
    const source = {
      projectId: "default",
      source: { kind: "nessa" as const, state: "armed" as const },
      sync: { state: "off" as const, sourceVersion: 1 },
    }
    let next: (() => void) | undefined
    gateway.follow = async function* (_project, { onState }) {
      for (const availableProvider of ["old", "configured"]) {
        yield { start: false, changes: [{ source: { ...source, availableProvider } }] }
        onState?.("live")
        await new Promise<void>((done) => {
          next = done
        })
      }
    }
    const { store } = harness(gateway)
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      availableProvider: "old",
    })
    next?.()
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      kind: "nessa",
      availableProvider: "configured",
    })
    expect(base.calls).toEqual([])
  })

  it("says that the source can't be read once it is live without one", async () => {
    const gateway = seeded(0)
    const silent = Object.create(gateway) as InMemoryIssues
    let live: (() => void) | undefined
    silent.follow = async function* (_project, { onState }) {
      live = () => onState?.("live")
      yield { start: true, changes: [] }
      await new Promise(() => undefined)
    }
    const { store } = harness(silent)
    await settle()
    expect(selectProjectSource(store.getState(), "default")).toBeUndefined()
    live?.()
    expect(selectProjectSource(store.getState(), "default")).toBe("unreadable")
  })

  it("lets go of the source it knew once the follow says it can't be read", async () => {
    const gateway = Object.create(seeded(0)) as InMemoryIssues
    let next: (() => void) | undefined
    const source = {
      projectId: "default",
      source: { kind: "nessa" as const, state: "armed" as const },
      sync: { state: "off" as const, sourceVersion: 1 },
    }
    gateway.follow = async function* (_project, { onState }) {
      for (const told of [{ source }, { sourceUnreadable: true as const }, { source }]) {
        yield { start: false, changes: [told] }
        onState?.("live")
        await new Promise<void>((done) => {
          next = done
        })
      }
    }
    const { store } = harness(gateway)
    const known = () => selectProjectSource(store.getState(), "default")
    await settle()
    expect(known()).toMatchObject({ kind: "nessa" })
    next?.()
    await settle()
    expect(known()).toBe("unreadable")
    next?.()
    await settle()
    expect(known()).toMatchObject({ kind: "nessa" })
  })

  it("sees a source that changed while it was cut off", async () => {
    const gateway = seeded(1)
    const { store } = harness(gateway)
    await settle()
    gateway.drop()
    await gateway.setSource({
      project: "default",
      source: { kind: "github", repository: "nessalabs/gateway" },
    })
    await settle()
    expect(store.getState().issues.copies.projects.default?.phase).toBe("live")
    expect(selectProjectSource(store.getState(), "default")).toMatchObject({
      kind: "github",
      version: 1,
    })
  })

  it("tells an open sheet of GitHub work read again, and of all of it after a cut", async () => {
    const gateway = seeded(2)
    const told: string[] = []
    const store = configureStore({ reducer: { issues: issuesReducer } })
    const events = issuesEvents(store.dispatch)
    const follower = followProject({
      project: "default",
      gateway,
      timers,
      copy: () => selectProjectCopy(store.getState(), "default"),
      events: { ...events, githubChanged: ({ issueId }) => told.push(issueId) },
    })
    followers.push(follower)
    gateway.githubRead("iss_1")
    await settle()
    gateway.touch("iss_1", { title: "Not GitHub" })
    gateway.githubRead("iss_2")
    await settle()
    expect(told).toEqual(["iss_1", "iss_2"])
    gateway.drop()
    await settle()
    expect(told.slice(2).sort()).toEqual(["iss_1", "iss_2"])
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

  it("[IFEED-015|test|longer-waits] waits longer each time a follow fails, and starts over only after it stayed live", async () => {
    const gateway = seeded(2)
    let clockNow = 1_700_000_000_000
    let fails = true
    let waitsFor: string | undefined
    let cut: (() => void) | undefined
    const flaky = Object.create(gateway) as InMemoryIssues
    flaky.follow = async function* (_project, { onState }) {
      if (fails) throw new Error("lost")
      yield { start: true, changes: [] }
      onState?.("live")
      await new Promise<void>((_, refuse) => {
        cut = () => {
          if (waitsFor) onState?.("waiting")
          refuse(new Error("lost"))
        }
      })
    }
    const clock = manualTimers()
    const at = { ...clock.timers, now: () => clockNow }
    const { copy } = harness(flaky, "default", at)
    const asked: number[] = []
    for (let round = 0; round < 4; round += 1) {
      await settle()
      asked.push(...clock.waits())
      fails = round < 3
      clock.runDue()
    }
    expect(asked).toEqual([0, 250, 1000, 2000])
    await settle()
    expect(copy().phase).toBe("live")
    cut?.()
    await settle()
    expect(copy().phase).toBe("down")
    expect(clock.waits()).toEqual([5000])
    clock.runDue()
    await settle()
    waitsFor = "the connection"
    clockNow += FOLLOW_STEADY_MS
    cut?.()
    await settle()
    expect(clock.waits()).toEqual([10_000])
    waitsFor = undefined
    clock.runDue()
    await settle()
    clockNow += FOLLOW_STEADY_MS
    cut?.()
    await settle()
    expect(clock.waits()).toEqual([0])
  })

  it("drops what a stopped follow still gives", async () => {
    const gateway = seeded(2)
    let give: (() => void) | undefined
    const late = Object.create(gateway) as InMemoryIssues
    late.follow = async function* (_project, { onState }) {
      await new Promise<void>((done) => {
        give = done
      })
      onState?.("live")
      yield { start: true, changes: [{ issue: { issueId: "late" } as IssueCard }] }
    }
    const { copy, follower } = harness(late)
    await settle()
    follower.stop()
    give?.()
    await settle()
    expect([copy().phase, copy().held]).toEqual(["down", {}])
  })

  it("[IFEED-014|test|followed-again] keeps an earlier copy on screen until the whole new one is there", async () => {
    const gateway = seeded(3)
    const { copy, store, follower } = harness(gateway)
    await settle()
    follower.stop()
    gateway.restore((issue) => issue.issueId !== "iss_2")
    const painted = new Set<string>()
    store.subscribe(() => painted.add(Object.keys(copy().held).join(" ")))
    const again = followProject({
      project: "default",
      gateway,
      timers,
      copy,
      events: issuesEvents(store.dispatch),
    })
    followers.push(again)
    await settle()
    expect([...painted]).toEqual(["iss_1 iss_2 iss_3", "iss_1 iss_3"])
    expect(copy().phase).toBe("live")
  })
})

describe("an issue's sub-issue rows", () => {
  const day = 24 * 60 * 60 * 1000
  const base = 1_700_000_000_000

  function family() {
    let at = base - 40 * day
    const gateway = inMemoryIssues({ now: () => at, pause })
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
    const pages = gateway.calls.filter((call) => call === "children").length
    gateway.release()
    await settle()
    expect(copy().children[parent.issueId]).toEqual({ epoch: second, phase: "complete" })
    expect(gateway.calls.filter((call) => call === "children").length).toBe(pages)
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

  it("[IFEED-016|test|a-cut-child-read] reads the sub-tasks again when the connection was lost on the way", async () => {
    const { gateway, parent, old } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    gateway.hold()
    store.dispatch(
      issuesActions.detailOpened({ project: "default", issueId: parent.issueId }),
    )
    follower.look()
    await settle()
    expect(copy().children[parent.issueId]?.phase).toBe("reading")
    gateway.drop()
    await settle()
    expect(copy().phase).toBe("live")
    expect(copy().children[parent.issueId]?.phase).toBe("complete")
    expect(Object.hasOwn(copy().held, old.issueId)).toBe(true)
  })

  it("does not read again the children of a parent refused for good", async () => {
    const { gateway, parent } = family()
    const { store, copy, follower } = harness(gateway)
    await settle()
    gateway.children = () => Promise.reject(new NessaRpcError("issue_not_found", "gone"))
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
    expect(gateway.calls.filter((c) => c === "follow")).toHaveLength(2)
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
