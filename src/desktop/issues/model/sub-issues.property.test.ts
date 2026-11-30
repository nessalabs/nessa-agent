import { describe, expect, it } from "vitest"
import {
  boardCards,
  detailClosed,
  detailOpened,
  emptyCopy,
  frameArrived,
  pageArrived,
  subscribed,
  subscribing,
  type FeedCursor,
  type ProjectCopy,
} from "./issue-copy"
import {
  childRowsFailed,
  childRowsNeedRead,
  childRowsPage,
  childRowsSent,
  subIssues,
} from "./sub-issues"

interface Card {
  issueId: string
  number: number
  changeSeq: number
  version: number
  status: string
  parentId?: string
  childCount: number
}

function mulberry32(seed: number) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const parent = "p"
const kids = ["c1", "c2", "c3", "c4"]

type Flight =
  | {
      kind: "children"
      feed: number
      epoch: number
      issues: Card[]
      complete: boolean
      cursor?: number
    }
  | { kind: "failed"; feed: number; epoch: number; final: boolean }

class World {
  seq = 0
  inc = 1
  store = new Map<string, Card>()
  fresh = new Set<string>()
  copy: ProjectCopy<Card> = emptyCopy()
  sent = 0
  flights: Flight[] = []
  high = new Map<string, number>()

  constructor(readonly random: () => number) {
    this.put(parent, { status: "working" })
    kids.forEach((id, index) => {
      this.put(id, { status: index === 0 ? "done" : "todo", parentId: parent })
      if (index !== 0) this.fresh.add(id)
    })
    this.fresh.add(parent)
    this.load()
  }

  pick<T>(items: readonly T[]): T {
    return items[Math.floor(this.random() * items.length)]!
  }

  put(id: string, change: { status?: string; parentId?: string | null }) {
    this.seq += 1
    const old = this.store.get(id)
    const parentId =
      change.parentId === null ? undefined : (change.parentId ?? old?.parentId)
    this.store.set(id, {
      issueId: id,
      number: id === parent ? 0 : kids.indexOf(id) + 1,
      changeSeq: this.seq,
      version: (old?.version ?? 0) + 1,
      status: change.status ?? old?.status ?? "todo",
      childCount: 0,
      ...(parentId ? { parentId } : {}),
    })
    if (id !== parent) {
      const p = this.store.get(parent)!
      this.seq += 1
      this.store.set(parent, {
        ...p,
        changeSeq: this.seq,
        childCount: this.children().length,
      })
    }
  }

  children() {
    return kids.filter((id) => this.store.get(id)?.parentId === parent)
  }

  cards(ids: Iterable<string>) {
    return [...ids].map((id) => ({ ...this.store.get(id)! }))
  }

  load() {
    this.copy = subscribing(this.copy)
    const feed = this.copy.feed
    const head: FeedCursor = { incarnation: `i${this.inc}`, changeSeq: this.seq }
    this.copy = subscribed(this.copy, { feed, head, resumed: false })
    this.copy = pageArrived(this.copy, {
      feed,
      issues: this.cards(this.fresh),
      complete: true,
    })
  }

  resume() {
    this.copy = subscribing(this.copy)
    const rows = this.copy.children[parent]
    expect(rows === undefined || rows.phase === "want" || rows.phase === "complete").toBe(
      true,
    )
    this.copy = subscribed(this.copy, {
      feed: this.copy.feed,
      head: this.copy.cursor!,
      resumed: true,
    })
    expect(this.copy.phase).toBe("live")
  }

  deliver() {
    const at = this.copy.cursor!.changeSeq
    const next = [...this.store.values()]
      .filter((card) => card.changeSeq > at)
      .sort((a, b) => a.changeSeq - b.changeSeq)[0]
    if (!next) return
    this.copy = frameArrived(this.copy, {
      feed: this.copy.feed,
      after: this.copy.cursor!,
      cursor: { incarnation: `i${this.inc}`, changeSeq: next.changeSeq },
      issues: [{ ...next }],
    })
  }

  step() {
    const roll = this.random()
    if (roll < 0.2) {
      const id = this.pick(kids)
      const moving = this.random() < 0.3
      this.put(id, {
        status: this.pick(["todo", "working", "review", "done", "canceled"]),
        ...(moving ? { parentId: this.random() < 0.5 ? parent : null } : {}),
      })
      this.fresh.add(id)
    } else if (roll < 0.45) {
      this.deliver()
    } else if (roll < 0.5) {
      this.copy = detailOpened(this.copy, parent)
    } else if (roll < 0.53) {
      this.copy = detailClosed(this.copy, parent)
    } else if (roll < 0.7) {
      const want = childRowsNeedRead(this.copy, parent)
      if (!want) return
      this.copy = childRowsSent(this.copy, { parent, epoch: want.epoch })
      const feed = this.copy.feed
      if (this.random() < 0.1) {
        this.flights.push({
          kind: "failed",
          feed,
          epoch: want.epoch,
          final: this.random() < 0.3,
        })
        return
      }
      const above = this.children()
        .map((id) => this.store.get(id)!)
        .filter((card) => card.number > (want.cursor ?? 0))
        .sort((a, b) => a.number - b.number)
      const page = above.slice(0, 2)
      const complete = above.length <= 2
      this.flights.push({
        kind: "children",
        feed,
        epoch: want.epoch,
        issues: page.map((card) => ({ ...card })),
        complete,
        ...(complete ? {} : { cursor: page.at(-1)!.number }),
      })
    } else if (roll < 0.92) {
      if (this.flights.length === 0) return
      const index = Math.floor(this.random() * this.flights.length)
      const [flight] = this.flights.splice(index, 1)
      if (flight!.kind === "failed")
        this.copy = childRowsFailed(this.copy, { parent, ...flight! })
      else this.copy = childRowsPage(this.copy, { parent, ...flight! })
    } else if (roll < 0.95) {
      this.inc += 1
      this.load()
    } else {
      this.resume()
    }
  }

  check() {
    const copy = this.copy
    for (const card of Object.values(copy.held)) {
      const seen = this.high.get(card.issueId) ?? 0
      expect(card.changeSeq).toBeGreaterThanOrEqual(seen)
      this.high.set(card.issueId, card.changeSeq)
      const now = this.store.get(card.issueId)!
      if (card.changeSeq === now.changeSeq) expect(card.parentId).toBe(now.parentId)
    }
    for (const card of boardCards(copy)) expect(this.fresh.has(card.issueId)).toBe(true)
    const list = subIssues(copy, parent)
    for (const row of list.rows) expect(row.card).toBe(copy.held[row.card.issueId])
    const rows = copy.children[parent]
    if (rows?.phase === "complete" && copy.cursor!.changeSeq === this.seq) {
      expect(list.rows.map((row) => row.card.issueId).sort()).toEqual(
        this.children().sort(),
      )
    }
  }
}

describe("sub-issue rows against their model's rules", () => {
  it("keep every rule over random runs", () => {
    for (let seed = 1; seed <= 150; seed += 1) {
      const world = new World(mulberry32(seed))
      for (let step = 0; step < 100; step += 1) {
        world.step()
        world.check()
      }
    }
  }, 30_000)
})
