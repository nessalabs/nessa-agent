import { expect, it } from "vitest"
import type { OwnerAskShown } from "./owner-ask"
import { ownerQuestion } from "./owner-question"

const ask: OwnerAskShown = {
  askId: "0".repeat(32),
  question: "Ship it today?",
  choices: [
    { label: "Ship", consequence: "It goes out today.", undo: "costly" },
    { label: "Wait", consequence: "It waits for Monday.", undo: "easy" },
  ],
  recommended: 1,
  reason: "Nobody is around today.",
}
const told = (shown: OwnerAskShown) =>
  ownerQuestion(shown, "Press to choose it.").questions[0]?.options.map(
    ({ description }) => description,
  )

it("[PANELASK-017|test|a-decision-on-the-card] a decision is one question with one pick or own words, and keeps what each option says", () => {
  const { message, questions } = ownerQuestion(ask, "")
  expect(message).toBe("Ship it today?")
  expect(questions).toHaveLength(1)
  expect(questions[0]).toMatchObject({
    prompt: "Ship it today?",
    multiSelect: false,
    freeText: true,
  })
  expect(questions[0]?.options.map(({ value }) => value)).toEqual(["Ship", "Wait"])
  expect(told(ask)).toEqual([
    "It goes out today. Costly to undo.",
    "Recommended. It waits for Monday. Nobody is around today. Easy to undo.",
  ])
  expect(ownerQuestion({ ...ask, summary: "The export fix." }, "").message).toBe(
    "The export fix.",
  )
})

it("[PANELASK-017|test|a-folder-says-where] an option that needs a folder says how to give it", () => {
  const choices = [
    { label: "Here", consequence: "Work there.", picks: "folder" as const },
  ]
  expect(told({ ...ask, choices, recommended: 0, reason: "" })).toEqual([
    "Recommended. Work there. Press to choose it.",
  ])
})
