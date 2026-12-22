import { expect, it } from "vitest"
import { sampleDecisionInsights } from "./sample-decision-insights"

it("[DSCR-008|test|helper-stale-rereads] a helper change on an old revision answers stale and tells readers to read again", async () => {
  const insights = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let told = 0
  insights.subscribe(() => {
    told += 1
  })
  const { helper } = await insights.read("payments")
  expect(await insights.setHelper("payments", { kind: "own" }, helper.rev + 1)).toEqual({
    status: "stale",
  })
  expect(told).toBe(1)
  const saved = await insights.setHelper("payments", { kind: "own" }, helper.rev)
  const after = await insights.read("payments")
  expect(saved).toEqual({ status: "done", helper: after.helper })
  expect(after.helper.rev).toBeGreaterThan(helper.rev)
})

it("[DHLP-009|test|sample-uses-helper-model] refuses in the sample what the helper model refuses", async () => {
  const insights = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const { helper } = await insights.read(null)
  for (const change of [
    { kind: "inherit" },
    { kind: "own" },
    { kind: "setModel", agent: " ", model: "claude-sonnet-4" },
    { kind: "set", key: "answer", on: true },
  ] as const)
    expect(await insights.setHelper(null, change, helper.rev)).toEqual({
      status: "refused",
    })
  expect((await insights.read(null)).helper).toEqual(helper)
})
