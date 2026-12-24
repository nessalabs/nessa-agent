import { expect, it } from "vitest"
import { refusalWords } from "./refusal-words"

it("[PAGEUI-001|test|stopped-by-a-person] says that a person at Nessa stopped the page", () => {
  expect(refusalWords({ kind: "page_stopped" })).toBe(
    "Nessa stopped this page, so nobody can open it. A person at Nessa looked at it and decided this.",
  )
})
