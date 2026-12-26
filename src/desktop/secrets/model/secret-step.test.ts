import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import type { FoundSecret } from "./find-secrets"
import {
  closedStep,
  stepOn,
  type SecretStep,
  type StepEffect,
  type StepEvent,
} from "./secret-step"
import { stepTitle } from "./secret-words"

const found = (value: string, name: string): FoundSecret => ({
  value,
  name,
  service: "OpenAI",
  at: [],
})
const text = "use one-key and two-key"
const both = [found("one-key", "ONE"), found("two-key", "TWO")]
const opened = stepOn(closedStep, { type: "send", text, found: both }).step

function after(events: readonly StepEvent[], from: SecretStep = opened) {
  const effects: StepEffect[] = []
  let step = from
  for (const event of events) {
    const turn = stepOn(step, event)
    step = turn.step
    if (turn.effect) effects.push(turn.effect)
  }
  return { step, effects }
}

it("[NAMEDSECRET-002|test|the-step-opens] asks before anything is sent", () => {
  const turn = stepOn(closedStep, { type: "send", text, found: both })
  expect(turn.effect).toBeUndefined()
  expect(turn.step).toMatchObject({
    at: "asking",
    rows: [{ name: "ONE" }, { name: "TWO" }],
  })
  const plain = stepOn(closedStep, { type: "send", text: "hello", found: [] })
  expect(plain).toEqual({
    step: closedStep,
    effect: { type: "send", was: "hello", text: "hello", names: [] },
  })
})

it("[NAMEDSECRET-002|test|not-a-key] goes as typed once nothing in it is a key", () => {
  const one = after([{ type: "not-a-key", row: 0 }])
  expect(one.effects).toEqual([])
  expect(one.step).toMatchObject({ at: "asking", rows: [{ name: "TWO" }] })
  const none = after([{ type: "not-a-key", row: 0 }], one.step)
  expect(none.step.at).toBe("closed")
  expect(none.effects).toEqual([{ type: "send", was: text, text, names: [] }])
})

it("asks for a name of its own for each key", () => {
  const { step, effects } = after([
    { type: "named", row: 1, name: "one" },
    { type: "keep", keepIn: "memory" },
  ])
  expect(step).toMatchObject({ at: "asking", problem: { why: "name_twice", row: 1 } })
  expect(effects).toEqual([])
  const empty = after(
    [
      { type: "named", row: 0, name: "" },
      { type: "keep", keepIn: "vault" },
    ],
    step,
  )
  expect(empty.step).toMatchObject({ problem: { why: "name_missing", row: 0 } })
})

it("offers the next name when one is taken", () => {
  const { step } = after([
    { type: "keep", keepIn: "memory" },
    { type: "refused", attempt: 1, row: 0, why: "secret_name_taken" },
  ])
  expect(step).toMatchObject({
    at: "asking",
    rows: [{ name: "ONE_2" }, { name: "TWO" }],
    problem: { why: "secret_name_taken", row: 0 },
  })
})

it("[NAMEDSECRET-004|test|vault-dismissed] keeps the step open and sends nothing", () => {
  const { step, effects } = after([
    { type: "keep", keepIn: "vault" },
    { type: "unlocked", attempt: 1, open: false },
  ])
  expect(step.at).toBe("asking")
  expect(effects).toEqual([{ type: "unlock", attempt: 1 }])
})

interface World {
  readonly step: SecretStep
  readonly draft: string
  readonly asked: readonly StepEffect[]
  readonly sent: readonly string[]
  readonly kept: readonly string[]
  readonly said: number
  readonly edits: number
  readonly presses: number
  readonly keeps: number
}

const changed = "use one-key only"

function turned(world: World, event: StepEvent): World {
  const { step, effect } = stepOn(world.step, event)
  if (!effect) return { ...world, step }
  if (effect.type !== "send") return { ...world, step, asked: [...world.asked, effect] }
  const sends = effect.was === world.draft
  return {
    ...world,
    step,
    sent: sends ? [...world.sent, effect.text] : world.sent,
    draft: sends ? "" : world.draft,
  }
}

it("[NAMEDSECRET-003|test|every-order] sends once at most, and never a key nobody spoke for", () => {
  const start: World = {
    step: closedStep,
    draft: text,
    asked: [],
    sent: [],
    kept: [],
    said: 0,
    edits: 0,
    presses: 0,
    keeps: 0,
  }
  const actions = [
    "send",
    "save",
    "use",
    "not-a-key",
    "back",
    "edit",
    "answer:yes",
    "answer:no",
    "answer:half",
  ] as const
  const result = checkReachable<World, (typeof actions)[number]>({
    initial: start,
    actions,
    maxStates: 60_000,
    step(world, action) {
      switch (action) {
        case "send":
          if (world.draft === "" || world.presses >= 3) return undefined
          return turned(
            {
              ...world,
              presses: world.presses + 1,
              said: world.step.at === "closed" ? 0 : world.said,
            },
            {
              type: "send",
              text: world.draft,
              found: both.filter(({ value }) => world.draft.includes(value)),
            },
          )
        case "save":
          if (world.keeps >= 3) return undefined
          return turned(
            { ...world, keeps: world.keeps + 1 },
            { type: "keep", keepIn: "vault" },
          )
        case "use":
          if (world.keeps >= 3) return undefined
          return turned(
            { ...world, keeps: world.keeps + 1 },
            { type: "keep", keepIn: "memory" },
          )
        case "not-a-key":
          return world.step.at === "asking"
            ? turned({ ...world, said: world.said + 1 }, { type: "not-a-key", row: 0 })
            : undefined
        case "back":
          return turned(world, { type: "back" })
        case "edit":
          if (world.edits > 0 || world.draft === "") return undefined
          return turned(
            { ...world, draft: changed, edits: 1 },
            { type: "draft", text: changed },
          )
        default: {
          const [first, ...asked] = world.asked
          if (first?.type !== "unlock" && first?.type !== "keep") return undefined
          const yes = action === "answer:yes"
          const { attempt } = first
          if (first.type === "unlock")
            return turned({ ...world, asked }, { type: "unlocked", attempt, open: yes })
          const kept = (
            yes ? first.rows : action === "answer:half" ? first.rows.slice(0, 1) : []
          ).map(({ value }) => value)
          return turned(
            { ...world, asked, kept: [...new Set([...world.kept, ...kept])] },
            yes
              ? { type: "kept", attempt }
              : { type: "refused", attempt, row: kept.length, why: "unavailable" },
          )
        }
      }
    },
    invariants: [
      { name: "at most once", check: ({ sent }) => sent.length <= 1 },
      {
        name: "a named key was kept",
        check: ({ sent, kept }) =>
          both.every(
            ({ value, name }) => !sent[0]?.includes(`$${name}`) || kept.includes(value),
          ),
      },
      {
        name: "a key left in was said not to be one",
        check: ({ sent, said }) =>
          both.filter(({ value }) => sent[0]?.includes(value)).length <= said,
      },
      {
        name: "nothing goes while the step is open",
        check: ({ step, sent }) => step.at === "closed" || sent.length === 0,
      },
    ],
  })
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(200)
})

it("says whose key it is", () => {
  const row = (service?: string) => ({ value: "", name: "", service })
  expect(stepTitle([row("OpenAI")])).toBe("This looks like an OpenAI key")
  expect(stepTitle([row("Groq")])).toBe("This looks like a Groq key")
  expect(stepTitle([row()])).toBe("This looks like an API key")
  expect(stepTitle([row(), row()])).toBe("2 API keys in this message")
})
