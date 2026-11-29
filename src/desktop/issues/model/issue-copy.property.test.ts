/**
 * Replays the rules of the three Issues models (`IssuesView.tla`,
 * `IssuesMoves.tla`, `IssuesHistory.tla`) against the real copy functions, in
 * a random order, and checks the models' invariants after every step. The
 * world beside the copy is a small store with one owner counter, a gateway
 * that pages, sends frames and takes moves only from the version they were
 * based on, and a connection that loses whatever is in flight.
 */
import { describe, expect, it } from "vitest"
import {
  canMove,
  detailNeedsRead,
  detailOpened,
  detailRead,
  detailReadSent,
  emptyCopy,
  feedDown,
  feedRefused,
  frameArrived,
  moveSent,
  moveSettled,
  pageArrived,
  subscribed,
  subscribing,
  type FeedCursor,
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
  | { kind: "page"; feed: number; issues: Card[]; complete: boolean; cursor?: number }
  | { kind: "frame"; feed: number; after: FeedCursor; cursor: FeedCursor; issues: Card[] }
  | { kind: "move"; issueId: string; requestId: string; issue?: Card }
  | { kind: "read"; feed: number; card: Card }
  | { kind: "subscribed"; feed: number; head: FeedCursor; resumed: boolean }
  | { kind: "refused"; feed: number }

class World {
  inc = 1
  seq = 0
  store = new Map<string, Card>()
  copy: ProjectCopy<Card, Card> = emptyCopy()
  flights: Flight[] = []
  /** Moves on their way to the gateway: the history they were drawn from. */
  moves: { issueId: string; requestId: string; base: number; inc: number; to: string }[] =
    []
  gw?: { feed: number; cursor: FeedCursor; paged: number; alive: boolean }
  high = new Map<string, number>()
  detailHigh = 0
  everShown = false
  nextRequest = 0
  refused = false
  connected = true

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

  head(): FeedCursor {
    return { incarnation: `inc${this.inc}`, changeSeq: this.seq }
  }

  sorted(): Card[] {
    return [...this.store.values()].sort((a, b) => a.issueId.localeCompare(b.issueId))
  }

  apply(next: ProjectCopy<Card, Card>) {
    const before = this.copy
    this.copy = next
    if (next.incarnation !== before.incarnation || next.phase === "ended") {
      this.high.clear()
      this.detailHigh = 0
    }
    this.follow()
    this.check()
  }

  /** What the feed follower does after every change: keep the open peek current. */
  follow() {
    const at = detailNeedsRead(this.copy, "i1")
    if (at === undefined || this.copy.phase === "replacing" || !this.connected) return
    this.copy = detailReadSent(this.copy, "i1", at)
    const card = this.store.get("i1")!
    this.flights.push({ kind: "read", feed: this.copy.feed, card: { ...card } })
  }

  subscribe() {
    if (this.refused) return
    this.copy = subscribing(this.copy)
    this.connected = true
    const after = this.copy.staging ? undefined : this.copy.cursor
    const head = this.head()
    const resumed =
      after !== undefined &&
      after.incarnation === head.incarnation &&
      after.changeSeq <= this.seq
    this.gw = {
      feed: this.copy.feed,
      cursor: resumed ? after : head,
      paged: 0,
      alive: true,
    }
    this.flights.push({ kind: "subscribed", feed: this.copy.feed, head, resumed })
  }

  /** The gateway reads the next page as the store stands now. */
  readPage() {
    const gw = this.gw
    if (!gw?.alive) return
    const copy = this.copy
    if (copy.phase !== "loading" && copy.phase !== "replacing") return
    if (this.flights.some((f) => f.kind === "page" || f.kind === "subscribed")) return
    const from = copy.staging ? (copy.staging.pageCursor ?? 0) : (copy.pageCursor ?? 0)
    const all = this.sorted()
    const issues = all.slice(from, from + 1)
    const complete = from + 1 >= all.length
    this.flights.push({
      kind: "page",
      feed: gw.feed,
      issues: issues.map((c) => ({ ...c })),
      complete,
      cursor: complete ? undefined : from + 1,
    })
  }

  /** The gateway sends the project's issues past its cursor, lowest first, as they stand. */
  deliver() {
    const gw = this.gw
    if (!gw?.alive) return
    const past = this.sorted()
      .filter((c) => c.changeSeq > gw.cursor.changeSeq)
      .sort((a, b) => a.changeSeq - b.changeSeq)
    if (past.length === 0) return
    const issues = past.slice(0, 1 + Math.floor(this.random() * past.length))
    const cursor = {
      incarnation: gw.cursor.incarnation,
      changeSeq: issues.at(-1)!.changeSeq,
    }
    this.flights.push({
      kind: "frame",
      feed: gw.feed,
      after: gw.cursor,
      cursor,
      issues: issues.map((c) => ({ ...c })),
    })
    gw.cursor = cursor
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

  /** The gateway takes a move only from the version it was based on. */
  takeMove() {
    const move = this.moves.shift()
    if (!move) return
    const card = this.store.get(move.issueId)
    if (card && card.version === move.base) {
      // NoCrossHistory: the base must come from the history the store has now.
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
    // Frames stay in order among themselves; other answers race them.
    const index = Math.floor(this.random() * this.flights.length)
    const firstFrame = this.flights.findIndex((f) => f.kind === "frame")
    const at =
      this.flights[index]!.kind === "frame" && firstFrame >= 0 ? firstFrame : index
    const [flight] = this.flights.splice(at, 1)
    switch (flight!.kind) {
      case "subscribed":
        return this.apply(subscribed(this.copy, flight!))
      case "page":
        return this.apply(pageArrived(this.copy, flight!))
      case "frame":
        return this.apply(frameArrived(this.copy, flight!))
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
    if (!this.gw?.alive) return
    this.gw.alive = false
    this.connected = false
    this.flights = []
    this.moves = []
    this.apply(feedDown(this.copy, { feed: this.copy.feed, connectionLost: true }))
  }

  /** The store is recreated or restored; its incarnation always rotates. */
  restore() {
    // A restore restarts the gateway, so it happens only with the connection gone.
    if (this.connected) return
    this.inc += 1
    this.seq = Math.floor(this.random() * 2)
    const kept = ids.slice(0, 1 + Math.floor(this.random() * ids.length))
    this.store = new Map()
    for (const id of kept) this.write(id, { status: this.pick(statuses) })
  }

  refuse() {
    if (!this.gw?.alive) return
    this.refused = true
    this.gw.alive = false
    this.flights.push({ kind: "refused", feed: this.gw.feed })
  }

  check() {
    const copy = this.copy
    const current = copy.incarnation === `inc${this.inc}`
    for (const [id, card] of Object.entries(copy.held)) {
      // NeverBackwards.
      const seen = this.high.get(id) ?? 0
      expect(card.changeSeq, `held ${id} went back`).toBeGreaterThanOrEqual(seen)
      this.high.set(id, card.changeSeq)
      // HeldIsReal.
      if (current && copy.phase !== "replacing") {
        const real = this.store.get(id)
        expect(real, `held ${id} the store does not have`).toBeDefined()
        expect(card.changeSeq).toBeLessThanOrEqual(real!.changeSeq)
      }
    }
    // LiveIsComplete (and LiveIsCurrentHistory while the gateway is reachable).
    if (copy.phase === "live" && current && copy.cursor) {
      for (const card of this.store.values()) {
        if (card.changeSeq <= copy.cursor.changeSeq) {
          expect(copy.held[card.issueId]?.changeSeq, `live without ${card.issueId}`).toBe(
            card.changeSeq,
          )
        }
      }
    }
    // EndedHoldsNothing.
    if (copy.phase === "ended") {
      expect(Object.keys(copy.held)).toEqual([])
      expect(Object.keys(copy.details)).toEqual([])
    }
    // NoEmptyPaint.
    if (copy.phase === "live") this.everShown = true
    if (this.everShown && copy.phase !== "ended") {
      expect(Object.keys(copy.held).length, "painted empty").toBeGreaterThan(0)
    }
    // OverlayHasRequest and PendingIsShown.
    for (const [id, pending] of Object.entries(copy.pending)) {
      const out =
        this.moves.some((m) => m.requestId === pending.requestId) ||
        this.flights.some((f) => f.kind === "move" && f.requestId === pending.requestId)
      expect(out, `pending move on ${id} with no request`).toBe(true)
    }
    // PeekNeverBackwards and PeekFollows.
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
    else if (roll < 0.14)
      this.seq += 1 // another project of the same owner
    else if (
      roll < 0.18 &&
      (this.copy.phase === "idle" ||
        (this.copy.phase === "down" && !this.gw?.alive) ||
        (this.copy.phase === "replacing" && !this.gw?.alive))
    )
      this.subscribe()
    else if (roll < 0.3) this.readPage()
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
    let reachedReplace = 0
    for (let seed = 1; seed <= 400; seed += 1) {
      const world = new World(mulberry32(seed))
      world.subscribe()
      let replaced = false
      for (let i = 0; i < 300; i += 1) {
        world.step()
        if (world.copy.phase === "replacing") replaced = true
      }
      if (world.everShown) reachedLive += 1
      if (replaced) reachedReplace += 1
    }
    // The runs must actually reach the states the rules are about.
    expect(reachedLive).toBeGreaterThan(300)
    expect(reachedReplace).toBeGreaterThan(20)
  })
})
