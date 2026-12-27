import { describe, expect, it } from "vitest"
import {
  canSend,
  fitsInline,
  inFront,
  openViewer,
  viewerReducer,
  type ViewerEvent,
  type ViewerState,
} from "./decisions-viewer"
import type { WaitingDecision } from "./waiting-decisions"
import type { OwnerAsk } from "./workspace-index"

function ask(askId: string, choices: OwnerAsk["choices"] = smallChoices): OwnerAsk {
  return { askId, question: `Question ${askId}`, choices, recommended: 0, reason: "Why" }
}

const smallChoices: OwnerAsk["choices"] = [
  { label: "Ship", consequence: "It ships Monday." },
  { label: "Hold", consequence: "It waits for the fix." },
]

function waiting(sessionId: string, askId: string, at = 0): WaitingDecision {
  return {
    sessionId,
    item: askId,
    title: `Chat ${sessionId}`,
    channelId: "general",
    agent: "Codex",
    ask: ask(askId),
    askedAtMs: at,
    blocking: true,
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

const chats = ["c1", "c2", "c3"] as const

interface World {
  next: number
  gateway: Map<string, string>
  listed: WaitingDecision[]
  viewer: ViewerState
  answers: Map<string, number>
  going: Map<string, number>
}

function listOf(gateway: Map<string, string>): WaitingDecision[] {
  return chats.flatMap((chat) => {
    const askId = gateway.get(chat)
    return askId ? [waiting(chat, askId)] : []
  })
}

function frontAsk(world: World): string | undefined {
  const { shown, index } = inFront(world.viewer, world.listed)
  return index >= 0 ? shown[index]?.ask.askId : undefined
}

function frontChat(world: World): string | undefined {
  const { shown, index } = inFront(world.viewer, world.listed)
  return index >= 0 ? shown[index]?.sessionId : undefined
}

function checkRules(world: World, seed: number, step: number) {
  const where = `seed ${seed} step ${step}`
  const { shown, index } = inFront(world.viewer, world.listed)
  if (shown.length > 0 !== (index >= 0 && index < shown.length))
    throw new Error(`FrontShown broke at ${where}`)
  for (const [askId, count] of world.answers)
    if (count > 1) throw new Error(`AnsweredOnce broke for ${askId} at ${where}`)
}

function run(seed: number, steps: number) {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]) => items[Math.floor(random() * items.length)] as T
  const world: World = {
    next: 1,
    gateway: new Map(),
    listed: [],
    viewer: openViewer([], undefined),
    answers: new Map(),
    going: new Map(),
  }
  const apply = (event: ViewerEvent) => {
    world.viewer = viewerReducer(world.viewer, event)
  }
  for (let step = 0; step < steps; step += 1) {
    const roll = random()
    if (roll < 0.15 && world.next < 12) {
      world.gateway.set(pick(chats), `a${world.next}`)
      world.next += 1
    } else if (roll < 0.22) {
      world.gateway.delete(pick(chats))
    } else if (roll < 0.37) {
      world.listed = listOf(world.gateway)
      apply({ type: "listed", listed: world.listed })
    } else if (roll < 0.52) {
      const { shown } = inFront(world.viewer, world.listed)
      if (shown.length)
        apply({
          type: "open",
          on: { sessionId: pick(shown).sessionId },
          listed: world.listed,
        })
    } else if (roll < 0.56) {
      apply({ type: "step", by: random() < 0.5 ? 1 : -1, listed: world.listed })
    } else if (roll < 0.6) {
      const { shown } = inFront(world.viewer, world.listed)
      const on = shown.length ? { sessionId: pick(shown).sessionId } : undefined
      world.viewer = openViewer(world.listed, on, world.viewer)
    } else if (roll < 0.78) {
      const chat = frontChat(world)
      const askId = frontAsk(world)
      if (chat && askId) {
        const before = world.viewer
        apply({
          type: "send",
          sessionId: chat,
          item: askId,
          message: sent,
          listed: world.listed,
        })
        if (world.viewer !== before) {
          world.going.set(chat, (world.going.get(chat) ?? 0) + 1)
          if ((world.going.get(chat) ?? 0) > 1)
            throw new Error(`OneFlightPerChat broke at seed ${seed} step ${step}`)
        }
      }
    } else {
      const flights = Object.entries(world.viewer.flights)
      if (flights.length) {
        const [chat, askId] = pick(flights)
        world.going.set(chat, 0)
        const roll = random()
        const outcome = roll < 0.6 ? "sent" : roll < 0.8 ? "unknown" : "failed"
        const landed = outcome === "sent" || (outcome === "unknown" && random() < 0.5)
        if (landed) {
          world.answers.set(askId, (world.answers.get(askId) ?? 0) + 1)
          if (world.gateway.get(chat) === askId) world.gateway.delete(chat)
        }
        const before = frontChat(world)
        const onIt = frontAsk(world) === askId
        apply({
          type: "settled",
          sessionId: chat,
          item: askId,
          outcome,
          listed: world.listed,
        })
        const after = frontChat(world)
        const stillShown = inFront(world.viewer, world.listed).shown.some(
          (each) => each.sessionId === before,
        )
        if (!onIt && before !== undefined && stillShown && after !== before)
          throw new Error(`NoStaleMove broke at seed ${seed} step ${step}`)
      }
    }
    checkRules(world, seed, step)
  }
}

const sent = { id: "m1", text: "Yes" }

describe("Needs you viewer (NeedsYouViewer.tla)", () => {
  it("keeps the model's rules over random runs", () => {
    for (let seed = 1; seed <= 400; seed += 1) run(seed, 120)
  })

  it("opens on the named ask, else the named chat", () => {
    const listed = [waiting("c1", "a1"), waiting("c2", "a2")]
    const byAsk = openViewer(listed, { sessionId: "c1", askId: "a2" })
    expect(inFront(byAsk, listed).index).toBe(1)
    const byChat = openViewer(listed, { sessionId: "c2" })
    expect(inFront(byChat, listed).index).toBe(1)
    expect(inFront(openViewer(listed, undefined), listed).index).toBe(0)
  })

  it("steps without wrapping, by J and K", () => {
    const listed = [waiting("c1", "a1"), waiting("c2", "a2")]
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, { type: "step", by: -1, listed })
    expect(inFront(state, listed).index).toBe(0)
    state = viewerReducer(state, { type: "step", by: 1, listed })
    state = viewerReducer(state, { type: "step", by: 1, listed })
    expect(inFront(state, listed).index).toBe(1)
  })

  it("moves to the next decision when the one in front is sent", () => {
    const listed = [waiting("c1", "a1"), waiting("c2", "a2"), waiting("c3", "a3")]
    let state = openViewer(listed, { sessionId: "c2" })
    state = viewerReducer(state, {
      type: "send",
      sessionId: "c2",
      item: "a2",
      message: sent,
      listed,
    })
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c2",
      item: "a2",
      outcome: "sent",
      listed,
    })
    const { shown, index } = inFront(state, listed)
    expect(shown.map((each) => each.ask.askId)).toEqual(["a1", "a3"])
    expect(shown[index]?.sessionId).toBe("c3")
  })

  it("[DSCR-005|test|why-against-recommendation] an answer counts as against the recommendation by the option it sent, not by its words", () => {
    const choices: OwnerAsk["choices"] = [
      { label: "Ship. Tomorrow", consequence: "It ships tomorrow." },
      { label: "Ship", consequence: "It ships now." },
    ]
    const listed = [{ ...waiting("c1", "a1"), ask: ask("a1", choices) }]
    const drafted = viewerReducer(openViewer(listed, { sessionId: "c1" }), {
      type: "draft",
      askId: "a1",
      draft: { choice: 1, note: "Tomorrow" },
    })
    const sending = (choice: number) =>
      viewerReducer(drafted, {
        type: "send",
        sessionId: "c1",
        item: "a1",
        message: { id: "m1", text: "Ship. Tomorrow", choice },
        listed,
      })
    expect(sending(0).going["a1"]?.against).toBeUndefined()
    expect(sending(1).going["a1"]?.against).toEqual({ choice: 1 })
  })

  it("stays where the person went when an earlier answer lands", () => {
    const listed = [waiting("c1", "a1"), waiting("c2", "a2"), waiting("c3", "a3")]
    let state = openViewer(listed, { sessionId: "c1" })
    state = viewerReducer(state, {
      type: "send",
      sessionId: "c1",
      item: "a1",
      message: sent,
      listed,
    })
    state = viewerReducer(state, { type: "open", on: { sessionId: "c3" }, listed })
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c1",
      item: "a1",
      outcome: "sent",
      listed,
    })
    const { shown, index } = inFront(state, listed)
    expect(shown[index]?.sessionId).toBe("c3")
  })

  it("stays on a chat that asked something new before its answer landed", () => {
    const first = [waiting("c1", "a1"), waiting("c2", "a2")]
    let state = openViewer(first, { sessionId: "c1" })
    state = viewerReducer(state, {
      type: "send",
      sessionId: "c1",
      item: "a1",
      message: sent,
      listed: first,
    })
    const replaced = [waiting("c1", "a9"), waiting("c2", "a2")]
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c1",
      item: "a1",
      outcome: "sent",
      listed: replaced,
    })
    const { shown, index } = inFront(state, replaced)
    expect(shown[index]?.ask.askId).toBe("a9")
  })

  it("refuses a second answer to a chat while one is going, and an answered ask", () => {
    const listed = [waiting("c1", "a1")]
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, {
      type: "send",
      sessionId: "c1",
      item: "a1",
      message: sent,
      listed,
    })
    expect(canSend(state, listed, "c1", "a1")).toBe(false)
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c1",
      item: "a1",
      outcome: "sent",
      listed,
    })
    expect(canSend(state, listed, "c1", "a1")).toBe(false)
    expect(inFront(state, listed).index).toBe(-1)
  })

  it("keeps a failed answer offered, with why", () => {
    const listed = [waiting("c1", "a1")]
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, {
      type: "send",
      sessionId: "c1",
      item: "a1",
      message: sent,
      listed,
    })
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c1",
      item: "a1",
      outcome: "failed",
      listed,
    })
    expect(state.failures.a1).toBe("failed")
    expect(canSend(state, listed, "c1", "a1")).toBe(true)
  })

  it("keeps picks by ask, so a replaced question starts unpicked", () => {
    let state = openViewer([waiting("c1", "a1")], undefined)
    state = viewerReducer(state, { type: "draft", askId: "a1", draft: { choice: 1 } })
    expect(state.drafts.a1).toEqual({ choice: 1 })
    expect(state.drafts.a2).toBeUndefined()
  })

  it("answers inline only when every choice is small", () => {
    expect(fitsInline(ask("a"))).toBe(true)
    expect(
      fitsInline(
        ask("a", [
          ...smallChoices,
          { label: "Later", consequence: "x", effort: "small" },
        ]),
      ),
    ).toBe(false)
    expect(
      fitsInline(
        ask("a", [
          { label: "Ship", consequence: "x", undo: "easy" },
          { label: "Hold", consequence: "y", undo: "no" },
        ]),
      ),
    ).toBe(false)
    expect(
      fitsInline(
        ask("a", [
          { label: "Ship", consequence: "x", undo: "easy" },
          { label: "Hold", consequence: "y", undo: "easy" },
        ]),
      ),
    ).toBe(true)
    expect(
      fitsInline(ask("a", [{ ...smallChoices[0]!, picks: "folder" }, smallChoices[1]!])),
    ).toBe(false)
    expect(
      fitsInline(
        ask("a", [{ label: "Ship", consequence: "é".repeat(61) }, smallChoices[1]!]),
      ),
    ).toBe(false)
    expect(
      fitsInline(
        ask("a", [{ label: "Ship", consequence: "e".repeat(120) }, smallChoices[1]!]),
      ),
    ).toBe(true)
  })
})

it("keeps an answer whose fate is unknown from being sent again", () => {
  const listed = [waiting("c1", "a1")]
  let state = openViewer(listed, undefined)
  state = viewerReducer(state, {
    type: "send",
    sessionId: "c1",
    item: "a1",
    message: sent,
    listed,
  })
  state = viewerReducer(state, {
    type: "settled",
    sessionId: "c1",
    item: "a1",
    outcome: "unknown",
    listed,
  })
  expect(state.failures.a1).toBe("unknown")
  expect(canSend(state, listed, "c1", "a1")).toBe(false)
})

it("pins the front when the list changes, so a chat that asks again does not take it back", () => {
  const both = [waiting("c1", "a1"), waiting("c2", "a2")]
  let state = openViewer(both, { sessionId: "c1" })
  const left = [waiting("c2", "a2")]
  state = viewerReducer(state, { type: "listed", listed: left })
  const again = [waiting("c1", "a3"), waiting("c2", "a2")]
  state = viewerReducer(state, { type: "listed", listed: again })
  const { shown, index } = inFront(state, again)
  expect(shown[index]?.sessionId).toBe("c2")
})

it("opens on the first decision when the named chat asks nothing", () => {
  const listed = [waiting("c1", "a1")]
  const state = openViewer(listed, { sessionId: "c9" })
  expect(state.front).toBe("a1")
})

it("keeps what was answered, going and unsure when the viewer opens again", () => {
  const listed = [waiting("c1", "a1"), waiting("c2", "a2"), waiting("c3", "a3")]
  let state = openViewer(listed, undefined)
  for (const [sessionId, askId] of [
    ["c1", "a1"],
    ["c2", "a2"],
    ["c3", "a3"],
  ] as const)
    state = viewerReducer(state, {
      type: "send",
      sessionId,
      item: askId,
      message: sent,
      listed,
    })
  state = viewerReducer(state, {
    type: "settled",
    sessionId: "c1",
    item: "a1",
    outcome: "sent",
    listed,
  })
  state = viewerReducer(state, {
    type: "settled",
    sessionId: "c2",
    item: "a2",
    outcome: "unknown",
    listed,
  })
  const again = openViewer(listed, { askId: "a1" }, state)
  expect(again.moved).toBe(false)
  expect(inFront(again, listed).shown.map((each) => each.ask.askId)).toEqual(["a2", "a3"])
  expect(canSend(again, listed, "c1", "a1")).toBe(false)
  expect(canSend(again, listed, "c2", "a2")).toBe(false)
  expect(canSend(again, listed, "c3", "a3")).toBe(false)
})

it("remembers the message each ask's send created, for Send again", () => {
  const listed = [waiting("c1", "a1")]
  let state = openViewer(listed, undefined)
  state = viewerReducer(state, {
    type: "send",
    sessionId: "c1",
    item: "a1",
    message: { id: "m7", text: "Ship" },
    listed,
  })
  expect(state.messages.a1).toEqual({ id: "m7", text: "Ship" })
})

it("[MODEL-080|test|answer-delivery] counts only the original late answer once and keeps a newer flight", () => {
  const original = [waiting("c1", "a1")]
  const sending = viewerReducer(openViewer(original, undefined), {
    type: "send",
    sessionId: "c1",
    item: "a1",
    message: sent,
    listed: original,
  })
  const listed = [waiting("c1", "a2")]
  const uncertain = viewerReducer(sending, {
    type: "settled",
    sessionId: "c1",
    item: "a1",
    outcome: "awaiting-transcript",
    listed,
  })
  const newer = viewerReducer(uncertain, {
    type: "send",
    sessionId: "c1",
    item: "a2",
    message: { id: "m2", text: "Hold" },
    listed,
  })
  const late = {
    type: "retired",
    sessionId: "c1",
    item: "a1",
    messageId: sent.id,
    outcome: "sent",
    listed,
  } as const
  expect(viewerReducer(newer, { ...late, sessionId: "c2" })).toBe(newer)
  expect(viewerReducer(newer, { ...late, item: "a2" })).toBe(newer)
  expect(viewerReducer(newer, { ...late, messageId: "m2" })).toBe(newer)
  const confirmed = viewerReducer(newer, late)
  expect(confirmed.answered).toMatchObject([
    { item: "a1", rows: [{ answer: sent.text }] },
  ])
  expect(confirmed.flights).toEqual({ c1: "a2" })
  expect(confirmed.front).toBe("a2")
  expect(confirmed.failures.a1).toBeUndefined()
  expect(confirmed.unsure).not.toContain("a1")
  expect(viewerReducer(confirmed, late)).toBe(confirmed)
})

describe("Hold an answer before it leaves (DecisionAnswerHold.tla)", () => {
  const listed = [waiting("c1", "a1"), waiting("c2", "b1")]
  const hold = (state: ViewerState, sessionId: string, item: string, now = listed) =>
    viewerReducer(state, { type: "hold", sessionId, item, text: "Ship", listed: now })

  it("holds one answer at a time, and only for an ask the list names", () => {
    const viewer = openViewer(listed, undefined)
    const held = hold(viewer, "c1", "a1")
    expect(held.held).toEqual({ sessionId: "c1", item: "a1", text: "Ship" })
    expect(hold(held, "c2", "b1")).toBe(held)
    expect(hold(viewer, "c1", "gone")).toBe(viewer)
    expect(
      viewerReducer(viewer, {
        type: "hold",
        sessionId: "c1",
        item: "a1",
        text: "  ",
        listed,
      }),
    ).toBe(viewer)
  })

  it("lets nothing go to the held chat, and keeps its pick, until the hold ends", () => {
    const held = hold(openViewer(listed, undefined), "c1", "a1")
    expect(canSend(held, listed, "c1", "a1")).toBe(false)
    expect(canSend(held, listed, "c2", "b1")).toBe(true)
    expect(
      viewerReducer(held, { type: "draft", askId: "a1", draft: { choice: 1 } }),
    ).toBe(held)
    const released = viewerReducer(held, { type: "release", item: "a1" })
    expect(released.held).toBeUndefined()
    expect(canSend(released, listed, "c1", "a1")).toBe(true)
  })

  it("lets Undo and release end only the hold they name", () => {
    const held = hold(openViewer(listed, undefined), "c1", "a1")
    expect(viewerReducer(held, { type: "unhold", item: "b1" })).toBe(held)
    expect(viewerReducer(held, { type: "unhold", item: "a1" }).held).toBeUndefined()
    expect(viewerReducer(held, { type: "release", item: "b1" })).toBe(held)
  })

  it("keeps the model's rules over random runs of hold, undo, release and replace", () => {
    for (let seed = 1; seed <= 200; seed += 1) {
      const random = mulberry32(seed)
      let gateway: string | undefined = "a1"
      let list = [waiting("c1", "a1")]
      let next = 2
      let viewer = openViewer(list, undefined)
      const undone = new Set<string>()
      const counted = new Map<string, number>()
      let holds = 0
      for (let step = 0; step < 40; step += 1) {
        const roll = random()
        if (roll < 0.15) {
          gateway = `a${next}`
          next += 1
        } else if (roll < 0.3) {
          list = gateway ? [waiting("c1", gateway)] : []
          viewer = viewerReducer(viewer, { type: "listed", listed: list })
        } else if (roll < 0.5) {
          const front = list[0]
          if (front) {
            const after = hold(viewer, "c1", front.item, list)
            if (after !== viewer) holds += 1
            viewer = after
          }
        } else if (roll < 0.65) {
          const item = viewer.held?.item
          if (item) {
            undone.add(`${item}#${holds}`)
            viewer = viewerReducer(viewer, { type: "unhold", item })
          }
        } else {
          const kept = viewer.held
          if (!kept) continue
          viewer = viewerReducer(viewer, { type: "release", item: kept.item })
          if (undone.has(`${kept.item}#${holds}`))
            throw new Error(`NoSendAfterUndo broke at seed ${seed} step ${step}`)
          const sent = viewerReducer(viewer, {
            type: "send",
            sessionId: "c1",
            item: kept.item,
            message: { id: `m${step}`, text: kept.text },
            listed: list,
          })
          if (sent === viewer) continue
          if (!list.some((each) => each.item === kept.item))
            throw new Error(`NoStaleRelease broke at seed ${seed} step ${step}`)
          if (gateway === kept.item) {
            counted.set(kept.item, (counted.get(kept.item) ?? 0) + 1)
            gateway = undefined
          }
          viewer = viewerReducer(sent, {
            type: "settled",
            sessionId: "c1",
            item: kept.item,
            outcome: "sent",
            listed: list,
          })
        }
      }
      for (const [item, count] of counted)
        if (count > 1) throw new Error(`AnsweredOnce broke for ${item} at seed ${seed}`)
    }
  })
})
