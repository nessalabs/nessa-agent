import { expect, it } from "vitest"

import { isPanelInUse } from "./in-use"

const resting = { draft: [], phase: "idle" as const }

it("[PANELAPP-012|test|words-not-sent-are-kept] counts words not sent and answers on their way, in any chat", () => {
  expect(isPanelInUse([])).toBe(false)
  expect(isPanelInUse([resting, { ...resting, remote: { running: false } }])).toBe(false)
  expect(
    isPanelInUse([resting, { ...resting, draft: [{ type: "text", text: "Half a th" }] }]),
  ).toBe(true)
  expect(isPanelInUse([{ ...resting, phase: "starting" }, resting])).toBe(true)
  expect(isPanelInUse([{ ...resting, remote: { running: true } }])).toBe(true)
})
