import { expect, it } from "vitest"
import { joinsRunningAnswer } from "./joins-answer"

it("[PANELSEND-001|test|joins-a-running-answer] a message joins the answer that runs", () => {
  expect(joinsRunningAnswer({ running: true, waiting: 0 })).toBe(true)
  expect(joinsRunningAnswer({ running: false, waiting: 0 })).toBe(false)
})

it("[PANELSEND-001|test|waits-behind-others] a message never overtakes one that waits", () => {
  expect(joinsRunningAnswer({ running: true, waiting: 1 })).toBe(false)
  expect(joinsRunningAnswer({ running: false, waiting: 1 })).toBe(false)
})
