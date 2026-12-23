import { describe, expect, it } from "vitest"
import {
  canMove,
  detailNeedsRead,
  detailOpened,
  detailRead,
  detailReadFailed,
  detailReadSent,
  emptyCopy,
  feedDown,
  feedRefused,
  feedLive,
  following,
  changesArrived,
  moveSent,
  moveSettled,
  startArrived,
  type ProjectCopy,
} from "./issue-copy"

interface Card {
  issueId: string
  changeSeq: number
  version: number
  status: string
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

const ids = ["i1", "i2", "i3"]
const statuses = ["backlog", "todo", "working", "done"]

type Flight =
  | { kind: "move"; issueId: string; requestId: string; issue?: Card }
  | { kind: "read"; feed: number; card: Card }
  | { kind: "refused"; feed: number }

class World {
  inc = 1
  seq = 0
  store = new Map<string, Card>()
  copy: ProjectCopy<Card, Card> = emptyCopy()
  flights: Flight[] = []
  moves: { issueId: string; requestId: string; base: number; inc: number; to: string }[] =
    []
  told = { inc: 0, seq: 0 }
  high = new Map<string, number>()
  detailHigh = 0
  everShown = false
  starts = 0
  nextRequest = 0
  refused = false
  connected = false

  constructor(readonly random: () => number) {
    for (const id of ids) this.write(id, { status: "todo" })
  }

  pick<T>(items: readonly T[]): T {
    return items[Math.floor(this.random() * items.length)]!
  }

  write(id: string, change: { status: string }) {
    this.seq += 1
    const old = this.store.get(id)
    this.store.set(id, {
      issueId: id,
      changeSeq: this.seq,
      version: (old?.version ?? 0) + 1,
      status: change.status,
    })
  }

  newest(from: number): Card[] {
    return [...this.store.values()]
      .filter((card) => card.changeSeq > from)
      .sort((a, b) => a.changeSeq - b.changeSeq)
      .map((card) => ({ ...card }))
  }

  apply(next: ProjectCopy<Card, Card>) {
    this.copy = next
    if (next.phase === "ended") this.forget()
    this.readsDetail()
    this.check()
  }

  forget() {
    this.high.clear()
    this.detailHigh = 0
  }

  readsDetail() {
    const at = detailNeedsRead(this.copy, "i1")
    if (at === undefined || !this.connected || !this.store.has("i1")) return
    this.copy = detailReadSent(this.copy, "i1", at)
    const card = this.store.get("i1")!
    this.flights.push({ kind: "read", feed: this.copy.feed, card: { ...card } })
  }

  follow(again: boolean) {
    if (this.refused) return
    if (again || this.copy.phase === "idle") this.copy = following(this.copy)
    this.connected = true
    if (again || this.told.inc !== this.inc) {
      this.starts += 1
      this.forget()
      this.told = { inc: this.inc, seq: this.seq }
      this.copy = startArrived(this.copy, {
        feed: this.copy.feed,
        issues: this.newest(0),
      })
    } else this.deliver()
    this.apply(feedLive(this.copy, { feed: this.copy.feed }))
  }

  deliver() {
    if (!this.connected) return
    const all = this.newest(this.told.seq)
    const issues = all.slice(0, 1 + Math.floor(this.random() * all.length))
    if (issues.length === 0) return
    this.told.seq = issues.at(-1)!.changeSeq
    this.apply(changesArrived(this.copy, { feed: this.copy.feed, issues }))
  }

  drag() {
    const id = this.pick(ids)
    if (!canMove(this.copy, id)) return
    const to = this.pick(statuses)
    const requestId = `r${++this.nextRequest}`
    const card = this.copy.held[id]!
    this.copy = moveSent(this.copy, { issueId: id, requestId, to })
    this.moves.push({
      issueId: id,
      requestId,
      base: card.version,
      inc: this.inc,
      to,
    })
    this.check()
  }

  takeMove() {
    const move = this.moves.shift()
    if (!move) return
    const card = this.store.get(move.issueId)
    if (card && card.version === move.base) {
      expect(move.inc, "a move based on another history was taken").toBe(this.inc)
      this.write(move.issueId, { status: move.to })
      this.flights.push({
        kind: "move",
        issueId: move.issueId,
        requestId: move.requestId,
        issue: { ...this.store.get(move.issueId)! },
      })
    } else {
      this.flights.push({
        kind: "move",
        issueId: move.issueId,
        requestId: move.requestId,
      })
    }
  }

  land() {
    if (this.flights.length === 0) return
    const at = Math.floor(this.random() * this.flights.length)
    const [flight] = this.flights.splice(at, 1)
    switch (flight!.kind) {
      case "move":
        return this.apply(moveSettled(this.copy, flight!))
      case "read":
        return this.apply(detailRead(this.copy, { ...flight!, data: flight!.card }))
      case "refused":
        return this.apply(
          feedRefused(this.copy, { feed: flight!.feed, code: "issue_not_permitted" }),
        )
    }
  }

  drop() {
    if (!this.connected) return
    this.connected = false
    const answered = this.flights.filter((flight) => flight.kind === "move")
    this.flights = [...answered, ...this.moves].map(({ issueId, requestId }) => ({
      kind: "move",
      issueId,
      requestId,
    }))
    this.moves = []
    this.copy = detailReadFailed(this.copy, { feed: this.copy.feed, issueId: "i1" })
    this.apply(feedDown(this.copy, { feed: this.copy.feed }))
  }

  restore() {
    if (this.connected || this.flights.length > 0) return
    this.inc += 1
    this.seq = Math.floor(this.random() * 2)
    const kept = ids.slice(0, 1 + Math.floor(this.random() * ids.length))
    this.store = new Map()
    for (const id of kept) this.write(id, { status: this.pick(statuses) })
  }

  refuse() {
    if (!this.connected) return
    this.refused = true
    this.flights.push({ kind: "refused", feed: this.copy.feed })
  }

  check() {
    const copy = this.copy
    const current = this.told.inc === this.inc
    for (const [id, card] of Object.entries(copy.held)) {
      const seen = this.high.get(id) ?? 0
      expect(card.changeSeq, `held ${id} went back`).toBeGreaterThanOrEqual(seen)
      this.high.set(id, card.changeSeq)
      if (current) {
        const real = this.store.get(id)
        expect(real, `held ${id} the store does not have`).toBeDefined()
        expect(card.changeSeq).toBeLessThanOrEqual(real!.changeSeq)
      }
    }
    if (copy.phase === "live" && current) {
      for (const card of this.store.values()) {
        if (card.changeSeq <= this.told.seq) {
          expect(copy.held[card.issueId]?.changeSeq, `live without ${card.issueId}`).toBe(
            card.changeSeq,
          )
        }
      }
    }
    if (copy.phase === "ended") {
      expect(Object.keys(copy.held)).toEqual([])
      expect(Object.keys(copy.details)).toEqual([])
    }
    if (copy.phase === "live") this.everShown = true
    if (this.everShown && copy.phase !== "ended") {
      expect(Object.keys(copy.held).length, "painted empty").toBeGreaterThan(0)
    }
    for (const [id, pending] of Object.entries(copy.pending)) {
      const out =
        this.moves.some((m) => m.requestId === pending.requestId) ||
        this.flights.some((f) => f.kind === "move" && f.requestId === pending.requestId)
      expect(out, `pending move on ${id} with no request`).toBe(true)
    }
    const detail = copy.details.i1
    if (detail) {
      expect(detail.changeSeq).toBeGreaterThanOrEqual(this.detailHigh)
      this.detailHigh = detail.changeSeq
      const readOut = this.flights.some((f) => f.kind === "read" && f.feed === copy.feed)
      if (copy.phase === "live" && !readOut && copy.held.i1) {
        expect(detail.changeSeq, "peek behind its card").toBeGreaterThanOrEqual(
          copy.held.i1.changeSeq,
        )
      }
    }
  }

  step() {
    const roll = this.random()
    if (roll < 0.1)
      this.write(this.pick(ids.filter((id) => this.store.has(id))), {
        status: this.pick(statuses),
      })
    else if (roll < 0.14) this.seq += 1
    else if (roll < 0.2 && !this.connected) this.follow(false)
    else if (roll < 0.21) this.follow(true)
    else if (roll < 0.42) this.deliver()
    else if (roll < 0.5) this.drag()
    else if (roll < 0.56) this.takeMove()
    else if (roll < 0.85) this.land()
    else if (roll < 0.88) this.drop()
    else if (roll < 0.9) this.restore()
    else if (roll < 0.905) this.refuse()
    else if (roll < 0.93) this.apply(detailOpened(this.copy, "i1"))
    else this.land()
  }
}

describe("the issues copy against its models' rules", () => {
  it("keeps every invariant over random runs", () => {
    let reachedLive = 0
    let startedOver = 0
    for (let seed = 1; seed <= 400; seed += 1) {
      const world = new World(mulberry32(seed))
      for (let i = 0; i < 300; i += 1) world.step()
      if (world.everShown) reachedLive += 1
      if (world.starts > 1) startedOver += 1
    }
    expect(reachedLive).toBeGreaterThan(300)
    expect(startedOver).toBeGreaterThan(20)
  })
})
