import { describe, expect, it } from "vitest"
import { answeredFields, answeredFraming, type AnsweredAsk } from "./answered-ask"

const options = ["Beach", "Town", "Hills"].map((label) => ({
  value: label.toLowerCase(),
  label,
}))
const ask = (choices: AnsweredAsk["choices"]): AnsweredAsk => ({
  message: "Before I plan the weekend",
  questions: [
    { key: "stay", prompt: "Where should you stay?", options },
    { key: "constructor", prompt: "Anything else?", options: [] },
  ],
  choices,
})

describe("an answered question in the chat", () => {
  it("[PANELASK-016|test|every-option-with-the-picked] keeps every option in the asked order and marks the picked ones", () => {
    const [stay] = answeredFields(ask([{ key: "stay", values: ["hills", "beach"] }]))
    expect(stay).toEqual({
      key: "stay",
      prompt: "Where should you stay?",
      options: [
        { label: "Beach", picked: true },
        { label: "Town", picked: false },
        { label: "Hills", picked: true },
      ],
      skipped: false,
    })
  })

  it("[PANELASK-016|test|own-words-and-skipped] shows typed words, and says skipped only where nothing was given", () => {
    const words = answeredFields(
      ask([{ key: "constructor", values: [], ownWords: " Bring a kite " }]),
    )
    expect(words.map(({ ownWords, skipped }) => [ownWords, skipped])).toEqual([
      [undefined, true],
      ["Bring a kite", false],
    ])
    expect(answeredFields(ask([])).every(({ skipped }) => skipped)).toBe(true)
    expect(
      answeredFields(ask([{ key: "stay", values: [], ownWords: null }]))[0].skipped,
    ).toBe(true)
  })

  it("[PANELASK-016|test|framing-once] shows the agent's framing only when no question repeats it", () => {
    expect(answeredFraming(ask([]))).toBe("Before I plan the weekend")
    expect(
      answeredFraming({ ...ask([]), message: "Where should you stay?" }),
    ).toBeUndefined()
  })
})
