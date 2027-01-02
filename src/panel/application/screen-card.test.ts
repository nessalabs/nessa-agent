import { beforeEach, expect, it, vi } from "vitest"
import type { CardShown } from "../model/card"
import { screenCard, type AnswerSent } from "./screen-card"

const near = { x: 4, y: 5 }
const from = { turn: "turn", near }
const ask = {
  askId: "size",
  question: "Which size?",
  choices: [
    { label: "S", means: "Small" },
    { label: "M", means: "Medium" },
  ],
}

function bench(
  sends: () => Promise<AnswerSent> = async () => "sent",
  clicks = true,
  hasPlace = true,
  hides = false,
) {
  const drawn: (CardShown | null)[] = []
  const did: string[] = []
  const fail = { next: false }
  let turns = 0
  const card = screenCard({
    draw: async (shown) => {
      if (fail.next) {
        fail.next = false
        throw new Error("no window")
      }
      drawn.push(shown)
      return hides ? "moved" : "shown"
    },
    takesClicks: async () => clicks,
    letGo: async (turn) => void did.push(`let go ${turn}`),
    carry: async (one, other) => {
      did.push(`carry ${one} to ${other}`)
      return hasPlace
        ? { screen: { app: "Mail", reach: "all" as const }, chat: "chat" }
        : null
    },
    answer: async ({ askId, label, turn, screen }) => {
      did.push(`answer ${askId} ${label} ${turn} ${screen?.app}`)
      return sends()
    },
    reply: async ({ chat, text, turn, screen }) => {
      did.push(`reply ${chat} ${text} ${turn} ${screen.app}`)
      return sends()
    },
    newTurn: () => `answer-${++turns}`,
    timers: {
      now: () => performance.now(),
      setTimeout: (run, ms) => setTimeout(run, ms),
      clearTimeout: (timer) => clearTimeout(timer as never),
    },
  })
  const pick = async () => {
    card.asks([ask])
    await card.ended(from, { askId: "size" })
    const number = drawn.at(-1)?.number ?? 0
    card.pressed({ kind: "picked", number, label: "M" })
    await vi.advanceTimersByTimeAsync(0)
    return number
  }
  const reply = async () => {
    await card.said(from, { text: "Why?", reply: {} })
    await card.ended(from)
    const number = drawn.at(-1)?.number ?? 0
    card.pressed({ kind: "replied", number, text: "Water" })
    await vi.advanceTimersByTimeAsync(0)
  }
  return { card, drawn, did, pick, reply, fail }
}

beforeEach(() => {
  vi.useFakeTimers()
  return () => vi.useRealTimers()
})

it("[ONSCREEN-011|test|leaves-by-itself] a line leaves after its time, and waits while the mouse is on it", async () => {
  const { card, drawn } = bench()
  await card.said(from, { text: "Here" })
  const number = drawn[0]?.number ?? 0
  expect(drawn).toEqual([
    { kind: "line", number, turn: "turn", near, text: "Here", isWriting: false, step: 0 },
  ])
  await vi.advanceTimersByTimeAsync(4_000)
  card.pressed({ kind: "attended", number, isAttended: true })
  await vi.advanceTimersByTimeAsync(60_000)
  expect(drawn).toHaveLength(1)
  card.pressed({ kind: "attended", number, isAttended: false })
  await vi.advanceTimersByTimeAsync(4_000)
  expect(drawn).toHaveLength(1)
  await vi.advanceTimersByTimeAsync(1_000)
  expect(drawn).toEqual([expect.anything(), null])
})

it("[ONSCREEN-012|test|answer-gets-the-field] an answer is sent once, by a turn that has the field", async () => {
  const { drawn, did, pick, card } = bench()
  const number = await pick()
  card.pressed({ kind: "picked", number, label: "S" })
  await vi.advanceTimersByTimeAsync(100_000)
  expect(did).toEqual(["carry turn to answer-1", "answer size M answer-1 Mail"])
  expect(drawn.at(-1)).toBeNull()
})

it("[ONSCREEN-012|test|answer-not-taken] an answer that was not taken brings the field and the choices back", async () => {
  const { drawn, did, pick } = bench(async () => "refused")
  await pick()
  expect(did.slice(2)).toEqual(["carry answer-1 to turn"])
  expect(drawn.at(-1)).toMatchObject({ kind: "question", isFailed: true })
  expect(drawn.at(-1)).not.toMatchObject({ picked: "M" })
  await vi.advanceTimersByTimeAsync(60_000)
  expect(did.at(-1)).toBe("let go turn")
  expect(drawn.at(-1)).toBeNull()
})

it("[ONSCREEN-012|test|answer-unsure] an answer that may have been taken is not offered again", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  for (const sends of [
    async () => "gone" as const,
    async () => "unsure" as const,
    async () => Promise.reject(new Error("gone")),
  ]) {
    const { drawn, did, pick } = bench(sends)
    await pick()
    expect(did.slice(2)).toEqual(["let go answer-1"])
    expect(drawn.at(-1)).toBeNull()
  }
})

it("[ONSCREEN-013|test|no-clicks] a card that can't be clicked asks nothing", async () => {
  const { card, drawn, did } = bench(undefined, false)
  card.asks([ask])
  await card.ended(from, { askId: "size" })
  expect(drawn).toEqual([])
  expect(did).toEqual(["let go turn"])
})

it("[ONSCREEN-012|test|ended-late] a question whose turn ended before a new ask or a lost connection is not shown after it", async () => {
  for (const clear of ["newAsk", "lost"] as const) {
    const { card, drawn, did } = bench()
    card.asks([ask])
    const ended = card.ended(from, { askId: "size" })
    card[clear]()
    await ended
    expect(drawn).toEqual([])
    expect(did).toEqual(["let go turn"])
  }
})

it("[ONSCREEN-010|test|not-drawn] tells when a line could not be drawn", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const { card } = bench()
  const failing = screenCard({
    draw: () => Promise.reject(new Error("no window")),
    takesClicks: async () => true,
    letGo: async () => {},
    carry: async () => null,
    answer: async () => "sent",
    reply: async () => "sent",
    newTurn: () => "",
    timers: { now: () => 0, setTimeout: () => 0, clearTimeout: () => {} },
  })
  await expect(card.said(from, { text: "Here" })).resolves.toBe("shown")
  const hiding = bench(undefined, true, true, true).card
  await expect(hiding.said(from, { text: "Here" })).resolves.toBe("moved")
  await expect(failing.said(from, { text: "Here" })).rejects.toThrow("no window")
})

it("[ONSCREEN-039|test|not-there] a card that could not be drawn is not told of, until one is", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const { card, fail } = bench()
  await card.said(from, { text: "Old" })
  fail.next = true
  await expect(card.said(from, { text: "New" })).rejects.toThrow("no window")
  expect(card.shown()).toBeNull()
  await card.said(from, { text: "Newer" })
  expect(card.shown()).toEqual({ near, text: "Newer" })
})

it("[ONSCREEN-039|test|late-answer] an older drawing that answers late says nothing about the newest card", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  for (const isNewestThere of [true, false]) {
    const settles: ((isThere: boolean) => void)[] = []
    const card = screenCard({
      draw: () =>
        new Promise((resolve, reject) => {
          settles.push((isThere) =>
            isThere ? resolve("shown") : reject(new Error("no window")),
          )
        }),
      takesClicks: async () => true,
      letGo: async () => {},
      carry: async () => null,
      answer: async () => "sent",
      reply: async () => "sent",
      newTurn: () => "",
      timers: { now: () => 0, setTimeout: () => 0, clearTimeout: () => {} },
    })
    const settled = Promise.allSettled([
      card.said(from, { text: "Old" }),
      card.said(from, { text: "New" }),
    ])
    settles[1]?.(isNewestThere)
    await vi.advanceTimersByTimeAsync(0)
    settles[0]?.(!isNewestThere)
    await settled
    expect(card.shown()).toEqual(isNewestThere ? { near, text: "New" } : null)
  }
})

it("[ONSCREEN-039|test|never-shown] marks the host left out are forgotten, and not told of or drawn again", async () => {
  const { card, drawn } = bench(undefined, true, true, true)
  const at = { x: 8, y: 9 }
  await card.said(from, {
    text: "Here",
    at,
    marks: [{ kind: "box", from: at, to: near }],
  })
  expect(drawn[0]).toMatchObject({ at, marks: [expect.anything()] })
  expect(card.shown()).toEqual({ near, text: "Here" })
  await vi.advanceTimersByTimeAsync(1_000)
  expect(drawn).toHaveLength(2)
  expect(drawn[1]).toEqual({ ...drawn[0], at: undefined, marks: undefined })
})

it("[ONSCREEN-022|test|reply-gets-the-field] a reply goes to the chat of its turn, by a turn that has the field", async () => {
  const { reply, did, drawn } = bench()
  await reply()
  expect(did).toEqual(["carry turn to answer-1", "reply chat Water answer-1 Mail"])
  expect(drawn.at(-1)).toBeNull()
})

it("[ONSCREEN-022|test|reply-not-taken] a reply that was not taken brings the field back, and can be sent again", async () => {
  const { reply, did, drawn } = bench(async () => "refused")
  await reply()
  expect(did.slice(2)).toEqual(["carry answer-1 to turn"])
  expect(drawn.at(-1)).toMatchObject({ reply: { phase: "open", isFailed: true } })
  await vi.advanceTimersByTimeAsync(60_000)
  expect(did.at(-1)).toBe("let go turn")
  expect(drawn.at(-1)).toBeNull()
})

it("[ONSCREEN-022|test|reply-unsure] a reply that may have been taken, or has no chat left, is not offered again", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const unsure = bench(async () => Promise.reject(new Error("gone")))
  await unsure.reply()
  expect(unsure.did.slice(2)).toEqual(["let go answer-1"])
  const lost = bench(undefined, true, false)
  await lost.reply()
  expect(lost.did).toEqual(["carry turn to answer-1", "let go answer-1"])
  for (const { drawn } of [unsure, lost]) expect(drawn.at(-1)).toBeNull()
})

it("[ONSCREEN-022|test|answered-in-the-chat] a reply leaves when the person writes in the chat instead", async () => {
  const { card, did, drawn } = bench()
  await card.said(from, { text: "Why?", reply: {} })
  expect(card.replying()).toBe("turn")
  await card.ended(from)
  card.spoken("another")
  expect(drawn.at(-1)).not.toBeNull()
  card.spoken("turn")
  expect(drawn.at(-1)).toBeNull()
  expect(card.replying()).toBeNull()
  expect(did).toEqual(["let go turn"])
})

it("[ONSCREEN-013|test|no-clicks-no-reply] a card that can't be clicked keeps only the line", async () => {
  const { card, did, drawn } = bench(undefined, false)
  await card.said(from, { text: "Why?", reply: {} })
  await card.ended(from)
  expect(drawn.at(-1)).toMatchObject({ text: "Why?" })
  expect(drawn.at(-1)).not.toMatchObject({ reply: expect.anything() })
  expect(did).toEqual(["let go turn"])
})

it("[ONSCREEN-022|test|ended-before-refused] a turn that ends before it is known to be refused lets nothing go", async () => {
  for (const way of ["reply", "pick"] as const) {
    const waiting: ((sent: AnswerSent) => void)[] = []
    const held = bench(() => new Promise((done) => waiting.push(done)))
    await held[way]()
    await held.card.ended({ turn: "answer-1", near })
    expect(held.did.join()).not.toContain("let go")
    waiting[0]?.("refused")
    await vi.advanceTimersByTimeAsync(0)
    expect(held.did.at(-1)).toBe("carry answer-1 to turn")
    expect(held.drawn.at(-1)).not.toBeNull()
  }
})

it("[ONSCREEN-012|test|ended-before-taken] a turn that ends before it is known to be taken ends right after", async () => {
  let settle = (_sent: AnswerSent) => {}
  const { card, did, pick } = bench(() => new Promise((done) => (settle = done)))
  await pick()
  await card.ended({ turn: "answer-1", near })
  settle("sent")
  await vi.advanceTimersByTimeAsync(0)
  expect(did.at(-1)).toBe("let go answer-1")
})

it("[ONSCREEN-012|test|ended-early-then-late] an end that waited for its answer is no newer than when it came", async () => {
  for (const clear of ["newAsk", "lost"] as const) {
    let settle = (_sent: AnswerSent) => {}
    const { card, drawn, did, pick } = bench(() => new Promise((done) => (settle = done)))
    await pick()
    card.asks([ask, { ...ask, askId: "next" }])
    await card.ended({ turn: "answer-1", near }, { askId: "next" })
    card[clear]()
    settle("sent")
    await vi.advanceTimersByTimeAsync(0)
    expect(drawn.at(-1)).toBeNull()
    expect(did.at(-1)).toBe("let go answer-1")
  }
})

it("[ONSCREEN-041|test|asked-while-it-caught-up] a question of a turn whose words were waited for doesn't come over a newer ask", async () => {
  const { card, drawn, did } = bench()
  card.asks([ask])
  let arrive = () => {}
  const ended = card.ended(
    from,
    { askId: "size" },
    () => new Promise((done) => (arrive = done)),
  )
  card.newAsk()
  arrive()
  await ended
  expect(drawn).toEqual([])
  expect(did).toEqual(["let go turn"])
})

it("[ONSCREEN-040|test|lost-strokes] says that strokes don't show once the ones before them left", async () => {
  const { card, drawn } = bench()
  const spot = { x: 1, y: 1 }
  const marks = [{ kind: "line", from: spot, to: spot, path: [spot, spot] }] as const
  const line = { text: "Here", marks }
  expect(await card.wrote(from, "a", line, false)).toBe("shown")
  card.pressed({ kind: "movedOn", number: drawn.at(-1)?.number ?? 0 })
  expect(await card.wrote(from, "a", { ...line, text: "Here it is" }, false)).toBe(
    "moved",
  )
  expect(await card.wrote(from, "a", { text: "Here it is now" }, true)).toBe("shown")
})
