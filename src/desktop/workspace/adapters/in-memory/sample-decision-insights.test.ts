import { expect, it } from "vitest"
import { sampleDecisionInsights } from "./sample-decision-insights"

it("[DSCR-008|test|helper-stale-rereads] a helper change on an old revision answers stale and tells readers to read again", async () => {
  const insights = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let told = 0
  insights.subscribe(() => {
    told += 1
  })
  const { helper } = await insights.read("payments")
  expect(await insights.setHelper("payments", { kind: "own" }, helper.rev + 1)).toBe(
    "stale",
  )
  expect(told).toBe(1)
  expect(await insights.setHelper("payments", { kind: "own" }, helper.rev)).toBe("done")
  const after = await insights.read("payments")
  expect(after.helper.rev).toBeGreaterThan(helper.rev)
})
