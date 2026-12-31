import { expect, it } from "vitest"
import {
  checksSaid,
  pullFreshMs,
  readAgainMs,
  type CheckRun,
  type PullFacts,
  type PullTrouble,
} from "./pull-checks"

const runs = (pass: number, fail = 0, pending = 0): CheckRun[] =>
  (["pass", "fail", "pending"] as const).flatMap((status, at) =>
    Array.from({ length: [pass, fail, pending][at] ?? 0 }, (_, index) => ({
      name: `${status} ${index + 1}`,
      status,
      detail: status === "pending" && index === 1 ? "Running" : "Queued",
    })),
  )

const pull = (given: Partial<PullFacts>): PullFacts => ({
  title: "Put the composer on one line",
  state: "open",
  checks: "pending",
  runs: [],
  everyCheckTold: true,
  ...given,
})

const { moving, settled } = pullFreshMs

it.each<[string, Partial<PullFacts>, object, number | undefined]>([
  [
    "merged",
    { state: "merged", checks: "pass", everyCheckTold: false },
    { look: "merged", words: "Merged" },
    undefined,
  ],
  [
    "closed",
    { state: "closed", checks: "pass", everyCheckTold: false },
    { look: "quiet", words: "Closed" },
    settled,
  ],
  ["no checks", {}, { look: "quiet", words: "No checks yet" }, settled],
  [
    "running",
    { runs: runs(9, 0, 5) },
    { look: "counting", passed: 9, failed: 0, total: 14, now: "pending 2" },
    moving,
  ],
  [
    "one failed while others run",
    { checks: "fail", runs: runs(9, 1, 1) },
    { look: "counting", passed: 9, failed: 1, total: 11, now: "pending 1" },
    moving,
  ],
  [
    "running, too many to tell",
    { runs: runs(63, 0, 1), everyCheckTold: false },
    { look: "running", words: "Checks are running" },
    moving,
  ],
  [
    "failed",
    { checks: "fail", runs: runs(12, 2) },
    { look: "failed", words: "2 of 14 checks failed" },
    settled,
  ],
  [
    "failed, too many to tell",
    { checks: "fail", runs: runs(12, 2), everyCheckTold: false },
    { look: "failed", words: "Some checks failed" },
    settled,
  ],
  [
    "passed",
    { checks: "pass", runs: runs(14) },
    { look: "passed", words: "All 14 checks passed" },
    settled,
  ],
  [
    "one passed",
    { checks: "pass", runs: runs(1) },
    { look: "passed", words: "1 check passed" },
    settled,
  ],
  [
    "passed, too many to tell",
    { checks: "pass", runs: runs(64), everyCheckTold: false },
    { look: "passed", words: "All checks passed" },
    settled,
  ],
  [
    "unreadable",
    { everyCheckTold: false },
    { look: "quiet", words: "Not every check could be read" },
    settled,
  ],
])("says how the checks stand when %s (CHATVIEW-030)", (_, given, said, again) => {
  expect(checksSaid(pull(given))).toEqual(said)
  expect(readAgainMs({ kind: "read", pull: pull(given) })).toBe(again)
})

it("asks again after a trouble, and not where the person may not read (CHATVIEW-030)", () => {
  const troubles: PullTrouble[] = [
    "signedOut",
    "locked",
    "missing",
    "refused",
    "unreachable",
  ]
  for (const why of troubles) expect(readAgainMs({ kind: "trouble", why })).toBe(settled)
  expect(readAgainMs({ kind: "notTheirs" })).toBeUndefined()
})
