import { describe, expect, it } from "vitest"
import { keptDraftUnder, type KeptDraft, type KeptDrafts } from "../model/kept-draft"
import { qualifyEntityId } from "../model/gateway-id"
import { createDraftKeeper } from "./draft-keeper"
import type { DraftsRehomed, KeptDraftStore } from "./ports"

const draft = (sessionId: string, text: string): KeptDraft => ({
  sessionId,
  text,
  images: [],
  quotes: [],
  unsent: [],
})

function world(kept: readonly KeptDraft[] = []) {
  const reached = { route: 1 as number | null, gone: false }
  const listeners: (() => void)[] = []
  const disk = new Map(kept.map((each) => [each.sessionId, each]))
  const fail = { read: 0, write: 0 }
  const timers: { ms: number; run: () => void }[] = []
  const writes: string[][] = []
  let hold: Promise<void> | null = null
  const store: KeptDraftStore = {
    async read() {
      if (fail.read-- > 0) throw new Error("locked")
      return [...disk.values()]
    },
    async write(changes) {
      writes.push([...changes.keys()])
      await hold
      if (fail.write-- > 0) throw new Error("disk full")
      for (const [id, change] of changes)
        if (change) disk.set(id, change)
        else disk.delete(id)
    },
  }
  const keeper = createDraftKeeper({
    store,
    gateways: {
      lasting: (id) => id.replace(/\.\d+$/, ""),
      current: (name) =>
        name === "local"
          ? name
          : name === "guest:g" && reached.route !== null
            ? `${name}.${reached.route}`
            : undefined,
      standing: (name) => (name === "local" ? "here" : reached.gone ? "gone" : "unknown"),
      onChange: (listener) => void listeners.push(listener),
    },
    after: (ms, run) => timers.push({ ms, run }),
  })
  let now: KeptDrafts = {}
  const returned: KeptDraft[][] = []
  const rehomed: DraftsRehomed[] = []
  return {
    open: () =>
      keeper.open({
        held: () => now,
        returned(drafts) {
          returned.push([...drafts])
          now = {
            ...now,
            ...Object.fromEntries(drafts.map((each) => [each.sessionId, each])),
          }
        },
        rehomed(change) {
          rehomed.push(change)
          const left = new Set([...change.gone, ...change.moved.map(({ id }) => id)])
          now = Object.fromEntries([
            ...Object.entries(now).filter(([id]) => !left.has(id)),
            ...change.moved.map(({ id, gatewayId }) => {
              const kept = keptDraftUnder(now[id], gatewayId)
              return [kept.sessionId, kept]
            }),
          ])
        },
      }),
    returned,
    rehomed,
    reach(route: number | null, gone = false) {
      Object.assign(reached, { route, gone })
      for (const listener of listeners) listener()
    },
    disk,
    fail,
    timers,
    writes,
    holdWrites() {
      let release = () => {}
      hold = new Promise((resolve) => (release = resolve))
      return () => {
        hold = null
        release()
      }
    },
    show(drafts: readonly KeptDraft[]) {
      now = Object.fromEntries(drafts.map((each) => [each.sessionId, each]))
      keeper.keep()
    },
    async settle() {
      for (let at = 0; at < 10; at++) await Promise.resolve()
    },
  }
}

const textOf = (disk: ReadonlyMap<string, KeptDraft>) =>
  Object.fromEntries([...disk].map(([id, each]) => [id, each.text]))

describe("keeping drafts on this device", () => {
  it("[DRAFTKEEP-002|unit|nothing-written-before-the-read] writes nothing until the kept drafts were read", async () => {
    const { open, returned, disk, writes, show, settle } = world([draft("a", "kept")])
    show([draft("b", "typed early")])
    await settle()
    expect(writes).toEqual([])
    open()
    await settle()
    expect(returned).toEqual([[draft("a", "kept")]])
    show([draft("a", "kept"), draft("b", "typed early")])
    await settle()
    expect(textOf(disk)).toEqual({ a: "kept", b: "typed early" })
  })

  it("[DRAFTKEEP-002|unit|newest-after-a-write] writes one batch at a time and ends on the newest text", async () => {
    const { open, disk, writes, show, settle, holdWrites } = world()
    open()
    await settle()
    const release = holdWrites()
    show([draft("a", "h")])
    show([draft("a", "he")])
    show([draft("a", "hey")])
    await settle()
    expect(writes).toEqual([["a"]])
    release()
    await settle()
    expect(writes).toEqual([["a"], ["a"]])
    expect(textOf(disk)).toEqual({ a: "hey" })
  })

  it("[DRAFTKEEP-002|unit|failed-write-tried-again] tries a failed write again with the text of that moment", async () => {
    const { open, disk, fail, timers, show, settle } = world()
    open()
    await settle()
    fail.write = 2
    show([draft("a", "one")])
    await settle()
    expect(textOf(disk)).toEqual({})
    show([draft("a", "one two")])
    timers.shift()?.run()
    await settle()
    expect(timers.map((timer) => timer.ms)).toEqual([2_000])
    timers.shift()?.run()
    await settle()
    expect(textOf(disk)).toEqual({ a: "one two" })
  })

  it("[DRAFTKEEP-002|unit|failed-read-tried-again] reads again when the first read fails", async () => {
    const { open, returned, fail, timers, settle } = world([draft("a", "kept")])
    fail.read = 1
    open()
    await settle()
    timers.shift()?.run()
    await settle()
    expect(returned).toEqual([[draft("a", "kept")]])
  })

  it("[DRAFTKEEP-002|unit|emptied-draft-removed] removes a draft nothing holds any more, in the same batch as its new home", async () => {
    const { open, disk, writes, show, settle } = world([draft("a", "moved")])
    open()
    await settle()
    show([draft("b", "moved")])
    await settle()
    expect(writes).toEqual([["a", "b"]])
    expect(textOf(disk)).toEqual({ b: "moved" })
  })

  const shared = (route: number | null) =>
    route === null
      ? qualifyEntityId("guest:g", "chat")
      : qualifyEntityId(`guest:g.${route}`, "chat")

  it("[DRAFTKEEP-006|unit|shared-chat-by-lasting-name] keeps a shared chat's draft under the name that lasts", async () => {
    const first = world()
    first.open()
    await first.settle()
    first.show([draft(shared(1), "for you")])
    await first.settle()
    expect(textOf(first.disk)).toEqual({ [shared(null)]: "for you" })

    const { open, returned, disk, reach, settle } = world([...first.disk.values()])
    reach(null)
    open()
    await settle()
    expect(returned).toEqual([])
    reach(7)
    await settle()
    expect(returned).toEqual([[draft(shared(7), "for you")]])
    expect(textOf(disk)).toEqual({ [shared(null)]: "for you" })
  })

  it("[DRAFTKEEP-006|unit|gateway-leaves-and-returns] moves the draft of a gateway that left to its new route once, also while a write is under way", async () => {
    const { open, returned, rehomed, disk, reach, show, settle, holdWrites } = world()
    open()
    await settle()
    const release = holdWrites()
    show([draft(shared(1), "for")])
    show([draft(shared(1), "for you")])
    reach(null)
    reach(2)
    reach(2)
    release()
    await settle()
    expect(rehomed).toEqual([
      { moved: [{ id: shared(1), gatewayId: "guest:g.2" }], gone: [] },
    ])
    expect(returned).toEqual([])
    expect(textOf(disk)).toEqual({ [shared(null)]: "for you" })
    show([draft(shared(2), "for you too")])
    await settle()
    expect(textOf(disk)).toEqual({ [shared(null)]: "for you too" })
  })

  it("[DRAFTKEEP-006|unit|returned-once] gives a waiting draft back once, however often its gateway is announced", async () => {
    const { open, returned, reach, settle } = world([draft(shared(null), "for you")])
    reach(null)
    open()
    await settle()
    for (let at = 0; at < 3; at++) reach(7)
    await settle()
    expect(returned).toEqual([[draft(shared(7), "for you")]])
  })

  it("[DRAFTKEEP-006|unit|removed-gateway-forgotten] forgets the drafts of a gateway that was removed", async () => {
    const { open, disk, reach, show, settle } = world([draft(shared(null), "for you")])
    reach(null)
    open()
    show([])
    await settle()
    expect(disk.size).toBe(1)
    reach(null, true)
    await settle()
    expect(disk.size).toBe(0)
  })
})
