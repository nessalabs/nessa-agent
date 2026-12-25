import { expect, it } from "vitest"
import { artifactBounds } from "@nessa/client/internal"
import { anchorOfSpan, spanOfAnchor } from "./artifact-anchor"

const plan =
  "Monday: rest day\n\nTuesday: walk\n\nWednesday: rest day\n\nThursday: home\n"

it("[LIVEUI-007|test|the-same-passage] follows a passage when the words beside it change", () => {
  const start = plan.lastIndexOf("rest day")
  const anchor = anchorOfSpan(plan, { start, end: start + 8 }, artifactBounds)
  if (!anchor) throw new Error("No anchor")
  expect(spanOfAnchor(plan, anchor)?.start).toBe(start)
  for (const [from, to] of [
    ["Thursday: home", "Thursday: fly home"],
    ["Tuesday: walk", "Tuesday: a long walk"],
  ] as const) {
    const now = plan.replace(from, to)
    expect(spanOfAnchor(now, anchor)?.start).toBe(now.lastIndexOf("rest day"))
  }
  const without = plan.replace("Wednesday: rest day\n\n", "")
  expect(spanOfAnchor(without, anchor)).toBeUndefined()
  expect(spanOfAnchor(`${without}\n${without}`, anchor)).toBeUndefined()
  expect(spanOfAnchor("nothing here", anchor)).toBeUndefined()
})

it("[LIVEUI-007|test|the-same-passage] finds one line of many alike in the same text, and none for a line that went at an edge", () => {
  const rows = "- [ ] check the smoke alarm battery\n".repeat(6)
  const third = rows.indexOf(
    "smoke",
    rows.indexOf("smoke", rows.indexOf("smoke") + 1) + 1,
  )
  const anchor = anchorOfSpan(rows, { start: third, end: third + 5 }, artifactBounds)
  expect(anchor && spanOfAnchor(rows, anchor)).toBeDefined()

  const names = "Alice met Bob\n\nThen they left\n\nPlan and Plan again\n\nAlice\n"
  const last = names.lastIndexOf("Alice")
  const end = anchorOfSpan(names, { start: last, end: last + 5 }, artifactBounds)
  expect(end && spanOfAnchor(names, end)?.start).toBe(last)
  expect(end && spanOfAnchor("Alice\n\nThey left\n\nPlan again\n", end)).toBeUndefined()

  const first = anchorOfSpan("Plan\n\nGo out\n", { start: 0, end: 4 }, artifactBounds)
  expect(first && spanOfAnchor("Go out and Plan again\n", first)).toBeUndefined()
})
