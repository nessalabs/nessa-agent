import { expect, it } from "vitest"
import { passedLater, type Standing, type ToolRun, type ToolRunEnd } from "./scorecard"
import { endWords, moreWords, span, standingWords, timeWords } from "./words"

it.each([
  [400, "0s"],
  [59_600, "1m"],
  [88_000, "1m 28s"],
  [3_600_000, "1h"],
  [19_440_000, "5h 24m"],
])("says a span of %i ms as %s", (ms, words) => expect(span(ms)).toBe(words))

it.each<[Standing, string]>([
  [{ state: "working" }, "Working"],
  [{ state: "stopped" }, "Stopped"],
  [{ state: "ready", isPushed: null, stillFailing: null }, "Ready to review"],
  [{ state: "needs_ok", tool: "pnpm test" }, "Needs your OK"],
  [{ state: "needs_answer", question: "Where?" }, "Needs your answer"],
  [{ state: "stuck", failedTimes: 3 }, "Stuck"],
])("says %o as %s", (standing, short) =>
  expect(standingWords(standing).short).toBe(short),
)

it("says nothing about a push it doesn’t know of", () => {
  const line = (isPushed: boolean | null, stillFailing: string | null) =>
    standingWords({ state: "ready", isPushed, stillFailing }).line
  expect(line(null, null)).toBeNull()
  expect(line(true, null)).toBeNull()
  expect(line(false, "pnpm lint")).toBe("Not pushed yet. pnpm lint still fails.")
})

it("leaves out a wait there was none of", () => {
  expect(timeWords({ totalMs: 5_000, waitedOnYouMs: 0, longestWait: null })).toBe("5s")
})

const run = (id: string, end: ToolRunEnd): ToolRun => ({
  id,
  turn: 1,
  turnText: "",
  spot: { turnId: "1" },
  end,
})

it("[CHATSCORE-005|test|passed-later] says that a failure passed later only when a newer run did", () => {
  const failed: ToolRunEnd = { state: "failed", why: null }
  const runs = [
    run("4", failed),
    run("3", { state: "completed", ms: null }),
    run("2", failed),
    run("1", { state: "not_run", by: "you" }),
  ]
  expect(runs.map((_, at) => passedLater(runs, at))).toEqual([false, false, true, false])
  expect(endWords(failed, true)).toBe("Passed later")
  expect(endWords(failed, false)).toBe("Failed")
})

it("says how many more there are to show", () => {
  expect(moreWords(7)).toBe("Show 7 more")
  expect(moreWords(1270)).toBe("Show 20 more of 1,270")
})
