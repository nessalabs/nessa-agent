// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { AnsweredAsk } from "../model/answered-ask"
import { AnsweredCard } from "./answered-card"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

const option = (label: string) => ({ value: label, label })
const ask: AnsweredAsk = {
  message: "Before I plan the weekend",
  questions: [
    { key: "day", prompt: "Which day?", options: [option("Saturday"), option("Sunday")] },
    { key: "stay", prompt: "Where?", options: [option("Beach"), option("Town")] },
    { key: "eat", prompt: "What food?", options: [option("Soup")] },
  ],
  choices: [
    { key: "day", values: ["Sunday"] },
    { key: "stay", values: [], ownWords: "A cabin" },
  ],
}
const rows = () => [...host.querySelectorAll("li")].map((each) => each.textContent)
const press = () => act(() => host.querySelector("button")?.click())

it("[PANELASK-016|test|folded-to-the-pick] shows only what was picked or written until its question is pressed, and folds again", () => {
  act(() => root.render(<AnsweredCard ask={ask} />))
  const folded = ["BSunday, picked", "A cabin, in your own words", "Skipped"]
  expect(rows()).toEqual(folded)
  expect(host.textContent).not.toContain(ask.message)
  const head = host.querySelector("button")
  expect(head?.textContent).toBe("Which day?")
  expect(head?.getAttribute("aria-expanded")).toBe("false")
  press()
  expect(head?.getAttribute("aria-expanded")).toBe("true")
  expect(rows()).toEqual([
    "ASaturday",
    "BSunday, picked",
    "ABeach",
    "BTown",
    "A cabin, in your own words",
    "ASoup",
    "Skipped",
  ])
  expect(host.textContent).toContain(ask.message)
  press()
  expect(rows()).toEqual(folded)
})
