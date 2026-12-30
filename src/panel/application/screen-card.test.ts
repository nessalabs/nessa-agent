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

function bench(sends: () => Promise<AnswerSent> = async () => "sent", clicks = true) {
  const drawn: (CardShown | null)[] = []
  const did: string[] = []
  let turns = 0
  const card = screenCard({
    draw: async (shown) => void drawn.push(shown),
    takesClicks: async () => clicks,
    letGo: async (turn) => void did.push(`let go ${turn}`),
    carry: async (one, other) => {
      did.push(`carry ${one} to ${other}`)
      return { app: "Mail" }
    },
    answer: async ({ askId, label, turn, screen }) => {
      did.push(`answer ${askId} ${label} ${turn} ${screen?.app}`)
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
    await card.ended(from, "size")
    const number = drawn.at(-1)?.number ?? 0
    card.pressed({ kind: "picked", number, label: "M" })
    await vi.advanceTimersByTimeAsync(0)
    return number
  }
  return { card, drawn, did, pick }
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
    { kind: "line", number, turn: "turn", near, text: "Here", step: 0 },
  ])
  await vi.advanceTimersByTimeAsync(4_000)
  card.pressed({ kind: "mouse", number, isOver: true })
  await vi.advanceTimersByTimeAsync(60_000)
  expect(drawn).toHaveLength(1)
  card.pressed({ kind: "mouse", number, isOver: false })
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
  await card.ended(from, "size")
  expect(drawn).toEqual([])
  expect(did).toEqual(["let go turn"])
})

it("[ONSCREEN-012|test|ended-late] a question whose turn ended before a new ask or a lost connection is not shown after it", async () => {
  for (const clear of ["newAsk", "lost"] as const) {
    const { card, drawn, did } = bench()
    card.asks([ask])
    const ended = card.ended(from, "size")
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
    newTurn: () => "",
    timers: { now: () => 0, setTimeout: () => 0, clearTimeout: () => {} },
  })
  await expect(card.said(from, { text: "Here" })).resolves.toBeUndefined()
  await expect(failing.said(from, { text: "Here" })).rejects.toThrow("no window")
})
