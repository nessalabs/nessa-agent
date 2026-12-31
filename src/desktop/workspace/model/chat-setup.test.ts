import { expect, it } from "vitest"
import {
  canStep,
  noSetup,
  stepSetup,
  type ChatSetup,
  type SetupEvent,
  type SetupState,
} from "./chat-setup"

const commands = ["npm ci"]
const asks: ChatSetup = { state: "asks", commands }
const running: ChatSetup = { state: "running", commands }
const failed: ChatSetup = {
  state: "failed",
  commands,
  at: 0,
  trouble: "unknown",
  said: "",
}

const after = (events: readonly SetupEvent[], from: SetupState = noSetup) =>
  events.reduce(stepSetup, from)
const told = (ticket: number, setup: ChatSetup | null): SetupEvent[] => [
  { kind: "read", ticket },
  { kind: "told", ticket, setup },
]

it("[WTSETUP-007|unit|the-newest-answer] shows only what the newest question was told", () => {
  const state = after([
    { kind: "read", ticket: 1 },
    { kind: "read", ticket: 2 },
    { kind: "read", ticket: 3 },
    { kind: "told", ticket: 2, setup: running },
  ])
  expect(state.setup).toBe(running)
  expect(stepSetup(state, { kind: "told", ticket: 1, setup: asks })).toBe(state)
  expect(stepSetup(state, { kind: "told", ticket: 3, setup: failed }).setup).toBe(failed)
  expect(stepSetup(state, { kind: "read", ticket: 1 })).toBe(state)
  const same = after(told(4, { ...running }), after(told(1, running)))
  expect(same.setup).toBe(running)
})

it("[WTSETUP-007|unit|one-step-at-a-time] takes one step at a time, and only a fitting one", () => {
  const asking = after(told(1, asks))
  expect(
    ["answer", "again", "close"].map((step) => canStep(asking, step as never)),
  ).toEqual([true, false, false])
  const answering = stepSetup(asking, { kind: "asked", step: "answer" })
  expect(answering.doing).toBe("answer")
  expect(stepSetup(answering, { kind: "asked", step: "answer" })).toBe(answering)
  const broken = after(told(1, failed))
  expect(
    ["answer", "again", "close"].map((step) => canStep(broken, step as never)),
  ).toEqual([false, true, true])
  expect(stepSetup(asking, { kind: "ended", answer: "done" })).toBe(asking)
})

it("[WTSETUP-007|unit|a-refusal-stays] keeps why a step was refused until something else is known", () => {
  const refused = after(
    [
      { kind: "asked", step: "again" },
      { kind: "ended", answer: "turned-off" },
    ],
    after(told(1, failed)),
  )
  expect(refused).toMatchObject({ doing: null, refused: "turned-off" })
  expect(after(told(2, { ...failed }), refused).refused).toBe("turned-off")
  expect(after(told(2, running), refused).refused).toBeNull()
  expect(stepSetup(refused, { kind: "looked" }).refused).toBeNull()
})

it("[WTSETUP-007|unit|the-newest-answer] drops what was read before a step ended", () => {
  const state = after(
    [
      { kind: "asked", step: "answer" },
      { kind: "read", ticket: 2 },
      { kind: "ended", answer: "done" },
      { kind: "told", ticket: 2, setup: running },
    ],
    after(told(1, asks)),
  )
  expect(state.setup).toBe(asks)
  expect(after(told(3, null), state).setup).toBeNull()
})
