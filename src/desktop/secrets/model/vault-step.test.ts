import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import type { SavedSecrets } from "./named-secrets"
import { closedStep, stepOn, type StepEvent, type StepTurn } from "./secret-step"

const KEY = `sk-proj-${"aB3dE6gH9jK2mN5pQ8".repeat(2)}`
const text = "use @vault here"
const saved: SavedSecrets = {
  items: [{ name: "GROQ_API_KEY", lastFour: "abcd", keptIn: "vault" }],
  vaultLocked: false,
}
const after = (...events: readonly StepEvent[]) =>
  events.reduce<StepTurn>((turn, event) => stepOn(turn.step, event), {
    step: closedStep,
  })
const typed = (words: string, query: string): StepEvent => ({
  type: "draft",
  text: words,
  word: { from: 4, to: 5 + query.length, query },
})
const open = typed(text, "vault")

it("[NAMEDSECRET-015|test|stays-with-its-word] lists once and follows the word", () => {
  expect(after(open).effect).toEqual({ type: "list", attempt: 0 })
  const narrowed = after(open, typed("use @va here", "va"))
  expect(narrowed.step).toMatchObject({
    at: "picking",
    attempt: 0,
    word: { query: "va" },
  })
  expect(narrowed.effect).toBeUndefined()
  expect(after(open, { type: "draft", text: "use @vault  here" }).step.at).toBe("closed")
})

it("[NAMEDSECRET-015|test|escape-leaves-the-word] until another word is written", () => {
  const left = [open, { type: "back" }] as const
  expect(after(...left, typed("use @va here", "va")).step.at).toBe("closed")
  const leftTheForm = [open, { type: "new-key" }, { type: "back" }] as const
  expect(after(...leftTheForm, typed("use @va here", "va")).step.at).toBe("closed")
  const spaced: StepEvent = { type: "draft", text: "use @v  here" }
  expect(after(...left, spaced, typed("use @v here", "v")).step.at).toBe("closed")
  expect(after(...left, { type: "draft", text: "use  here" }, open).step.at).toBe(
    "picking",
  )
  const other: StepEvent = {
    type: "draft",
    text: `${text} @`,
    word: { from: text.length + 1, to: text.length + 2, query: "" },
  }
  expect(after(...left, other).step.at).toBe("picking")
})

it("[NAMEDSECRET-013|test|picked] puts the name where the word stood", () => {
  const turn = after(
    open,
    { type: "listed", attempt: 0, told: { ok: true, value: saved } },
    { type: "picked", name: "GROQ_API_KEY" },
  )
  expect(turn.step.at).toBe("closed")
  expect(turn.effect).toEqual({
    type: "insert",
    was: text,
    text: "use $GROQ_API_KEY here",
  })
})

it("[NAMEDSECRET-015|test|known-keys-at-once] keeps them when the newest can't be had", () => {
  const { step } = after(
    open,
    { type: "listed", attempt: 0, told: { ok: true, value: saved } },
    { type: "listed", attempt: 0, told: { ok: false, why: "unanswered" } },
  )
  expect(step).toMatchObject({ at: "picking", saved: saved.items, why: "unanswered" })
})

it("[NAMEDSECRET-013|test|a-new-key] is named by what it is and kept first", () => {
  const asking = after(open, { type: "new-key" }, { type: "pasted", row: 0, value: KEY })
  expect(asking.step).toMatchObject({
    at: "asking",
    rows: [{ value: KEY, name: "OPENAI_API_KEY", service: "OpenAI" }],
  })
  const kept = stepOn(stepOn(asking.step, { type: "keep", keepIn: "memory" }).step, {
    type: "kept",
    attempt: 2,
  })
  expect(kept.effect).toEqual({
    type: "insert",
    was: text,
    text: "use $OPENAI_API_KEY here",
  })
  expect(
    after(open, { type: "new-key" }, { type: "keep", keepIn: "vault" }).step,
  ).toMatchObject({ at: "asking", problem: { why: "key_missing", row: 0 } })
})

it("[NAMEDSECRET-013|test|never-sends] in any order", () => {
  type World = { turn: StepTurn; keeps: number }
  const events = (attempt: number): readonly StepEvent[] => [
    open,
    { type: "listed", attempt, told: { ok: true, value: saved } },
    { type: "listed", attempt, told: { ok: false, why: "unanswered" } },
    { type: "picked", name: "GROQ_API_KEY" },
    { type: "new-key" },
    { type: "open-vault" },
    { type: "pasted", row: 0, value: KEY },
    { type: "not-a-key", row: 0 },
    { type: "keep", keepIn: "vault" },
    { type: "keep", keepIn: "memory" },
    { type: "unlocked", attempt, open: true },
    { type: "unlocked", attempt, open: false },
    { type: "kept", attempt },
    { type: "refused", attempt, row: 0, why: "secret_name_taken" },
    { type: "back" },
  ]
  const result = checkReachable<World, number>({
    initial: { turn: { step: closedStep }, keeps: 0 },
    actions: events(0).map((_, nth) => nth),
    maxStates: 60_000,
    step({ turn, keeps }, nth) {
      const event = events(turn.step.attempt)[nth]
      if (!event || keeps > 4) return undefined
      const next = stepOn(turn.step, event)
      return {
        turn: next,
        keeps: keeps + (next.step.attempt > turn.step.attempt ? 1 : 0),
      }
    },
    invariants: [
      { name: "nothing is sent", check: ({ turn }) => turn.effect?.type !== "send" },
      {
        name: "the word gives way to a name only",
        check: ({ turn }) =>
          turn.effect?.type !== "insert" ||
          /^use \$[A-Z]\w* here$/.test(turn.effect.text),
      },
    ],
  })
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(30)
})

it("[NAMEDSECRET-013|test|opens-when-typed] stays text when the message is sent", () => {
  expect(after(open, { type: "send", text, found: [] })).toEqual({
    step: { at: "closed", attempt: 1 },
    effect: { type: "send", was: text, text, names: [] },
  })
})
