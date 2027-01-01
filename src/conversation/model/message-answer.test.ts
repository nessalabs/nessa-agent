import { describe, expect, it } from "vitest"
import { answeredFields } from "./answered-ask"
import { textContent } from "./content"
import { expectedAnswer, messageAnswer, type MessageAnswered } from "./message-answer"
import type { UserTurn } from "./types"

const asked: MessageAnswered = {
  askId: "0".repeat(32),
  question: "How should they be grouped?",
  options: ["By source", "By name", "By name. Then by age"],
}
const field = (answered: MessageAnswered, message: string) => {
  const ask = messageAnswer(answered, message)
  return ask && answeredFields(ask)[0]
}
const picked = (answered: MessageAnswered, message: string) =>
  field(answered, message)?.options.flatMap((each) => (each.picked ? [each.label] : []))

it("[PANELASK-018|test|one-card-for-a-decision] a message that names an option is that option, with a note only where one was written", () => {
  expect(field({ ...asked, picked: 1 }, " by NAME ")).toEqual({
    key: asked.askId,
    prompt: asked.question,
    options: [
      { label: "By source", picked: false },
      { label: "By name", picked: true },
      { label: "By name. Then by age", picked: false },
    ],
    skipped: false,
  })
  expect(field({ ...asked, picked: 1 }, "By name. Keep the old one")?.ownWords).toBe(
    "Keep the old one",
  )
  expect(field({ ...asked, picked: 2 }, "By name. Then by age")?.ownWords).toBeUndefined()
})

it("[PANELASK-018|test|own-words-pick-nothing] other words are shown whole, and pick nothing", () => {
  expect(picked(asked, "By name, I think")).toEqual([])
  expect(field(asked, "By name, I think")?.ownWords).toBe("By name, I think")
})

it("[PANELASK-018|test|stays-a-message] words too long for a card, or none at all, stay a message", () => {
  expect(messageAnswer(asked, "x".repeat(500))).toBeDefined()
  expect(messageAnswer(asked, "x".repeat(501))).toBeUndefined()
  expect(messageAnswer({ ...asked, picked: 0 }, `By source. ${"x".repeat(501)}`)).toBe(
    undefined,
  )
  expect(messageAnswer({ ...asked, picked: 0 }, "Something else")).toBeUndefined()
  expect(messageAnswer({ ...asked, picked: 0 }, "")).toBeUndefined()
  expect(messageAnswer(asked, " ")).toBeUndefined()
})

describe("the answer a message is expected to be", () => {
  const asked = {
    askId: "0".repeat(32),
    question: "Ship?",
    options: ["Wait", "Wait. For Monday", "Ship"],
  }
  it("[PANELASK-019|test|only-what-is-sure] an option's exact words are that option, words that name none are own words, and the rest waits for the gateway", () => {
    const expected = (text: string, options = asked.options) =>
      expectedAnswer({ ...asked, options }, textContent(text), [])
    expect(expected(" Wait ")?.picked).toBe(0)
    expect(expected("Wait. For Monday")?.picked).toBe(1)
    expect(expected("After lunch")).toEqual(asked)
    for (const unsure of ["wait", "Ship. After lunch", "Wait, ask Bob first", "Shipping"])
      expect(expected(unsure)).toBeUndefined()
    expect(expected("Wait", ["WAIT", "Wait"])).toBeUndefined()
    expect(expected("été", ["Été", "Hiver"])).toBeUndefined()
  })

  it("[PANELASK-019|test|one-answer-for-a-decision] a message sent after the answer is no second answer, unless the answer did not arrive", () => {
    const answer = {
      id: "one",
      from: "user" as const,
      turnId: "one",
      receipt: "sending" as const,
      content: textContent("Ship"),
      answered: { ...asked, picked: 2 },
    }
    const next = (turn: UserTurn) =>
      expectedAnswer(asked, textContent("also the changelog"), [turn])
    expect(next(answer)).toBeUndefined()
    expect(next({ ...answer, receipt: "failed" })).toEqual(asked)
    expect(next({ ...answer, notSent: {} })).toEqual(asked)
    expect(next({ ...answer, answered: { ...answer.answered, askId: "other" } })).toEqual(
      asked,
    )
    const unsure = { ...answer, answered: undefined, sentWhileAsked: asked.askId }
    expect(next(unsure)).toBeUndefined()
    expect(next({ ...unsure, receipt: "failed" })).toEqual(asked)
  })
})
