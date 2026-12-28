import { describe, expect, it } from "vitest"
import {
  openViewer,
  viewerReducer,
  type ViewerEvent,
  type ViewerState,
} from "../../workspace/model/decisions-viewer"
import type { Decision } from "../../workspace/model/decisions"
import type { WaitingDecision } from "../../workspace/model/waiting-decisions"
import type { OwnerAsk } from "../../workspace/model/workspace-index"
import { decidedRows, questionView } from "./question-entry"

type Record = "waiting" | "decided" | "auto" | "replaced"

interface Flight {
  readonly askId: string
  arrived: boolean
}

interface World {
  asked: string[]
  rec: Map<string, Record>
  row: number
  rows: number
  beforeRow: number
  listedAsk: string | undefined
  listedRow: number
  viewer: ViewerState
  known: Decision[]
  reread: boolean
  flight: Flight | undefined
  count: Map<string, number>
}

const chat = "a"

function ask(askId: string): OwnerAsk {
  return {
    askId,
    question: `Question ${askId}`,
    choices: [
      { label: "Ship", consequence: "It ships." },
      { label: "Hold", consequence: "It waits." },
    ],
    recommended: 0,
    reason: "Why",
  }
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

const waitingAsk = (world: World) =>
  world.asked.find((askId) => world.rec.get(askId) === "waiting")

function listed(world: World): WaitingDecision[] {
  return world.listedAsk
    ? [
        {
          sessionId: chat,
          item: world.listedAsk,
          title: "Chat",
          channelId: "general",
          agent: "Codex",
          ask: ask(world.listedAsk),
          askedAtMs: world.listedRow,
          blocking: true,
        },
      ]
    : []
}

function newRow(world: World) {
  world.rows += 1
  world.row = world.rows
}

function record(world: World, askId: string): Decision {
  const state = world.rec.get(askId)
  return {
    ask: ask(askId),
    askedAtMs: 0,
    outcome:
      state === "waiting"
        ? { state: "waiting" }
        : state === "replaced"
          ? { state: "replaced", atMs: 1 }
          : {
              state: "decided",
              settledBy: state === "auto" ? ("auto_pick" as const) : ("session" as const),
              text: "Ship",
              choice: 0,
              atMs: 1,
            },
  }
}

function truth(state: Record | undefined) {
  if (state === "waiting") return "open"
  if (state === "replaced") return "replaced"
  return "decided"
}

function run(seed: number, steps: number) {
  const random = mulberry32(seed)
  const world: World = {
    asked: [],
    rec: new Map(),
    row: 0,
    rows: 0,
    beforeRow: 0,
    listedAsk: undefined,
    listedRow: 0,
    viewer: openViewer([], undefined),
    known: [],
    reread: false,
    flight: undefined,
    count: new Map(),
  }
  const apply = (event: ViewerEvent) => {
    world.viewer = viewerReducer(world.viewer, event)
  }
  let autoUsed = false
  for (let step = 0; step < steps; step += 1) {
    const where = `seed ${seed} step ${step}`
    const roll = random()
    const now = waitingAsk(world)
    const last = world.asked[world.asked.length - 1]
    if (roll < 0.1 && world.asked.length < 4) {
      const askId = `a${world.asked.length + 1}`
      if (now) world.rec.set(now, "replaced")
      world.asked.push(askId)
      world.rec.set(askId, "waiting")
      newRow(world)
      world.reread = true
    } else if (roll < 0.15 && now && !autoUsed) {
      autoUsed = true
      world.rec.set(now, "auto")
      world.beforeRow = world.row
      newRow(world)
    } else if (roll < 0.2 && last && world.rec.get(last) === "auto") {
      world.rec.set(last, "waiting")
      world.count.set(last, 0)
      world.row = world.beforeRow
    } else if (roll < 0.4) {
      const moved = world.listedRow !== world.row
      world.listedAsk = waitingAsk(world)
      world.listedRow = world.row
      if (moved) world.reread = true
      apply({ type: "listed", listed: listed(world) })
    } else if (roll < 0.55) {
      const shown = listed(world)[0]
      if (shown && !world.flight) {
        const before = world.viewer
        apply({
          type: "send",
          sessionId: chat,
          item: shown.ask.askId,
          message: { id: `m${step}`, text: "Ship" },
          listed: listed(world),
        })
        if (world.viewer.flights[chat] === shown.ask.askId && before !== world.viewer)
          world.flight = { askId: shown.ask.askId, arrived: false }
      }
    } else if (roll < 0.65) {
      const flight = world.flight
      if (flight && !flight.arrived && waitingAsk(world) === flight.askId) {
        flight.arrived = true
        world.rec.set(flight.askId, "decided")
        world.count.set(flight.askId, (world.count.get(flight.askId) ?? 0) + 1)
        newRow(world)
      }
    } else if (roll < 0.8) {
      const flight = world.flight
      if (flight) {
        world.flight = undefined
        const outcome = flight.arrived ? (random() < 0.8 ? "sent" : "unknown") : "failed"
        apply({
          type: "settled",
          sessionId: chat,
          item: flight.askId,
          outcome,
          listed: listed(world),
        })
        if (outcome === "sent") world.reread = true
      }
    } else if (world.reread) {
      world.reread = false
      world.known = world.asked.map((askId) => record(world, askId))
    }
    for (const [askId, count] of world.count)
      if (count > 1) throw new Error(`AtMostOneAnswer broke for ${askId} at ${where}`)
    const caughtUp =
      world.listedAsk === waitingAsk(world) &&
      world.listedRow === world.row &&
      !world.flight &&
      !world.reread
    if (!caughtUp) continue
    for (const askId of world.asked) {
      const view = questionView({
        askId,
        waiting: listed(world).find((each) => each.ask.askId === askId),
        held: world.viewer.decided.includes(askId),
        sent: world.viewer.messages[askId],
        record: { state: "read", decisions: world.known },
      })
      const shown = view.kind === "elsewhere" ? "open" : view.kind
      if (shown !== truth(world.rec.get(askId)))
        throw new Error(
          `TimelineIsAView broke for ${askId} at ${where}: ${shown} vs ${world.rec.get(askId)}`,
        )
    }
    const rows = decidedRows(
      world.asked.map((askId) => ({
        entryId: askId,
        askId,
        waiting: listed(world).find((each) => each.ask.askId === askId),
        held: world.viewer.decided.includes(askId),
        sent: world.viewer.messages[askId],
        record: { state: "read" as const, decisions: world.known },
      })),
    ).map((row) => row.entryId)
    const answered = world.asked.filter(
      (askId) => truth(world.rec.get(askId)) === "decided",
    )
    if (rows.join() !== answered.join())
      throw new Error(
        `TimelineIsAView broke for Activity at ${where}: ${rows.join()} vs ${answered.join()}`,
      )
  }
}

describe("answering a decision inside an issue (IssueDecisionAnswer.tla)", () => {
  it("keeps every rule over many random runs", () => {
    for (let seed = 1; seed <= 3000; seed += 1) run(seed, 80)
  })

  it("needs the one holder: a holder per place would admit one ask twice", () => {
    const one: WaitingDecision = {
      sessionId: chat,
      item: "a1",
      title: "Chat",
      channelId: "general",
      agent: "Codex",
      ask: ask("a1"),
      askedAtMs: 1,
      blocking: true,
    }
    const admits = (viewer: ViewerState) =>
      viewerReducer(viewer, {
        type: "send",
        sessionId: chat,
        item: "a1",
        message: { id: "m", text: "Ship" },
        listed: [one],
      }).flights[chat] === "a1"
    const shared = viewerReducer(openViewer([one], undefined), {
      type: "send",
      sessionId: chat,
      item: "a1",
      message: { id: "m", text: "Ship" },
      listed: [one],
    })
    expect(admits(shared) && shared.flights[chat] === "a1").toBe(true)
    expect(
      viewerReducer(shared, {
        type: "send",
        sessionId: chat,
        item: "a1",
        message: { id: "n", text: "Hold" },
        listed: [one],
      }),
    ).toBe(shared)
    expect(admits(openViewer([one], undefined))).toBe(true)
  })

  it("holds a sent ask only while the list still shows it", () => {
    const one: WaitingDecision = {
      sessionId: chat,
      item: "a1",
      title: "Chat",
      channelId: "general",
      agent: "Codex",
      ask: ask("a1"),
      askedAtMs: 1,
      blocking: true,
    }
    let viewer = openViewer([one], undefined)
    viewer = viewerReducer(viewer, {
      type: "send",
      sessionId: chat,
      item: "a1",
      message: { id: "m", text: "Ship" },
      listed: [one],
    })
    viewer = viewerReducer(viewer, {
      type: "settled",
      sessionId: chat,
      item: "a1",
      outcome: "sent",
      listed: [one],
    })
    expect(viewer.decided).toEqual(["a1"])
    expect(viewer.answered.length).toBe(1)
    viewer = viewerReducer(viewer, { type: "listed", listed: [] })
    expect(viewer.decided).toEqual([])
    viewer = viewerReducer(viewer, { type: "listed", listed: [one] })
    expect(viewer.decided).toEqual([])
  })

  it("keeps the ask visible without recording an answer when delivery is unconfirmed", () => {
    const one: WaitingDecision = {
      sessionId: chat,
      item: "a1",
      title: "Chat",
      channelId: "general",
      agent: "Codex",
      ask: ask("a1"),
      askedAtMs: 1,
      blocking: true,
    }
    let viewer = openViewer([one], undefined)
    viewer = viewerReducer(viewer, {
      type: "send",
      sessionId: chat,
      item: "a1",
      message: { id: "m", text: "Ship" },
      listed: [one],
    })
    viewer = viewerReducer(viewer, {
      type: "settled",
      sessionId: chat,
      item: "a1",
      outcome: "unconfirmed",
      listed: [one],
    })
    expect(viewer.answered).toEqual([])
    expect(viewer.unsure).toEqual(["a1"])
    expect(viewer.decided).toEqual([])
  })

  it("does not hold an ask the list had already dropped when the answer came back", () => {
    const one: WaitingDecision = {
      sessionId: chat,
      item: "a1",
      title: "Chat",
      channelId: "general",
      agent: "Codex",
      ask: ask("a1"),
      askedAtMs: 1,
      blocking: true,
    }
    let viewer = openViewer([one], undefined)
    viewer = viewerReducer(viewer, {
      type: "send",
      sessionId: chat,
      item: "a1",
      message: { id: "m", text: "Ship" },
      listed: [one],
    })
    viewer = viewerReducer(viewer, {
      type: "settled",
      sessionId: chat,
      item: "a1",
      outcome: "sent",
      listed: [],
    })
    expect(viewer.decided).toEqual([])
  })

  it("forgets a draft on undraft, but not while it is being sent", () => {
    const one: WaitingDecision = {
      sessionId: chat,
      item: "a1",
      title: "Chat",
      channelId: "general",
      agent: "Codex",
      ask: ask("a1"),
      askedAtMs: 1,
      blocking: true,
    }
    let viewer = openViewer([one], undefined)
    viewer = viewerReducer(viewer, { type: "draft", askId: "a1", draft: { own: "x" } })
    viewer = viewerReducer(viewer, { type: "undraft", askId: "a1" })
    expect(viewer.drafts).toEqual({})
    viewer = viewerReducer(viewer, { type: "draft", askId: "a1", draft: { choice: 0 } })
    viewer = viewerReducer(viewer, {
      type: "send",
      sessionId: chat,
      item: "a1",
      message: { id: "m", text: "Ship" },
      listed: [one],
    })
    viewer = viewerReducer(viewer, { type: "undraft", askId: "a1" })
    expect(viewer.drafts).toEqual({ a1: { choice: 0 } })
  })
})
