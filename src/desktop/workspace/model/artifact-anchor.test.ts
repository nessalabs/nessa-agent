import { expect, it } from "vitest"
import { artifactBounds } from "@nessa/client"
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
