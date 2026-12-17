import { expect, it } from "vitest"
import { sameTarget, type TraceTarget } from "./trace"
import {
  nextSelection,
  shownTarget,
  traceSelection,
  type TraceEvent,
  type TraceSelection,
} from "./trace-selection"

const a: TraceTarget = { metric: "a" }
const b: TraceTarget = { metric: "b" }
const bPart: TraceTarget = { metric: "b", part: "bug" }
const targets = [a, b, bPart]

const events: readonly TraceEvent[] = [
  ...targets.map((target): TraceEvent => ({ kind: "open", target })),
  ...targets.map((target): TraceEvent => ({ kind: "follow", target })),
  ...targets.map((target): TraceEvent => ({ kind: "drill", target })),
  { kind: "back" },
  { kind: "close" },
  { kind: "maximize" },
  { kind: "restore" },
  { kind: "replaced", version: "v2", exists: (target) => target.metric !== "b" },
  { kind: "replaced", version: "v3", exists: () => true },
]

function* runs(length: number): Generator<readonly TraceEvent[]> {
  if (length === 0) {
    yield []
    return
  }
  for (const head of runs(length - 1)) for (const event of events) yield [...head, event]
}

const same = (x: readonly TraceTarget[], y: readonly TraceTarget[]) =>
  x.length === y.length &&
  x.every((target, index) => sameTarget(target, y[index] ?? { metric: "" }))

function broken(
  before: TraceSelection,
  event: TraceEvent,
  after: TraceSelection,
): string | undefined {
  if (
    after.shown.some(
      (target, index) => index > 0 && sameTarget(after.shown[index - 1]!, target),
    )
  )
    return "the same target twice in a row"
  if (after.full && after.shown.length === 0) return "full size with nothing shown"
  if (event.kind === "maximize" && after.full !== before.shown.length > 0)
    return "maximize did not fill with what is shown"
  if (event.kind === "restore" && after.full) return "restore stayed full size"
  if (event.kind === "drill" && !(after.full && same(after.shown, [event.target])))
    return "drill did not fill with only its target"
  if (
    (event.kind === "follow" || event.kind === "back") &&
    after.shown.length > 0 &&
    after.full !== before.full
  )
    return "moving within the trace changed its size"
  if (event.kind === "replaced") {
    if (after.version !== event.version) return "kept an old version"
    if (after.shown.some((target) => !event.exists(target)))
      return "kept a target that is gone"
    if (!same(nextSelection(after, event).shown, after.shown))
      return "replacing twice changed it"
    return undefined
  }
  if (after.version !== before.version) return "changed version without a replace"
  if (event.kind === "close" && after.shown.length > 0) return "close left a target"
  if (event.kind === "back" && !same(after.shown, before.shown.slice(0, -1)))
    return "back did not pop"
  if (event.kind === "follow") {
    const top = shownTarget(after)
    if (!top || !sameTarget(top, event.target)) return "follow did not show its target"
    if (after.shown.length - before.shown.length > 1) return "follow pushed more than one"
  }
  if (event.kind === "open") {
    const first = before.shown[0]
    const toggled =
      before.shown.length === 1 && first !== undefined && sameTarget(first, event.target)
    if (!same(after.shown, toggled ? [] : [event.target]))
      return "open did not show only its target"
  }
  return undefined
}

it("[DASHBOARD-003|test|every-five-event-run] keeps every trace-panel invariant over every run of five events", () => {
  const failures: string[] = []
  let checked = 0
  for (const run of runs(5)) {
    let selection = traceSelection("v1")
    for (const [index, event] of run.entries()) {
      const after = nextSelection(selection, event)
      const problem = broken(selection, event, after)
      if (problem)
        failures.push(`${problem} after ${JSON.stringify(run.slice(0, index + 1))}`)
      selection = after
      checked += 1
    }
  }
  expect(failures.slice(0, 3)).toEqual([])
  expect(checked).toBe(events.length ** 5 * 5)
})
