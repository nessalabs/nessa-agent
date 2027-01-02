import { expect, it } from "vitest"
import sessions from "../../../../protocol/product/areas/sessions/schema.json"
import { checkReachable } from "../../model/check-reachable"
import {
  aboutOf,
  branchesAnswered,
  branchesAsked,
  branchesMissed,
  longestAbout,
  type BranchesRead,
} from "./chat-base"

const { about } = sessions.$defs.SessionBase.properties

it("[THREADBRANCH-005|unit|the-first-words-of-a-new-chat] what is sent fits the protocol", () => {
  expect(longestAbout).toBeLessThanOrEqual(about.maxLength)
  expect(longestAbout * 3).toBeLessThanOrEqual(about["x-utf8MaxBytes"])
  expect(aboutOf(` ${"é".repeat(longestAbout + 1)}`).about).toHaveLength(longestAbout)
  expect(aboutOf(`${"a".repeat(longestAbout - 1)}😀`).about).toHaveLength(
    longestAbout - 1,
  )
  expect(aboutOf("  ")).toEqual({})
})

it("[BASECHOICE-001|unit|newest-read-counts] holds the newest answer, in every order the answers can come", () => {
  interface Reads {
    readonly read: BranchesRead
    readonly out: readonly number[]
    readonly newest: number
    readonly failed: number
  }
  type Step = "ask" | { readonly ask: number; readonly ends: "answered" | "missed" }
  const result = checkReachable<Reads, Step>({
    initial: { read: branchesAsked(), out: [1], newest: 0, failed: 0 },
    actions: ({ read, out }) => [
      ...(read.asked < 4 ? (["ask"] as const) : []),
      ...out.flatMap((ask) => [
        { ask, ends: "answered" as const },
        { ask, ends: "missed" as const },
      ]),
    ],
    step: ({ read, out, newest, failed }, step) => {
      if (step === "ask") {
        const next = branchesAsked(read)
        return { read: next, out: [...out, next.asked], newest, failed }
      }
      const rest = out.filter((each) => each !== step.ask)
      if (step.ends === "missed")
        return {
          read: branchesMissed(read, step.ask),
          out: rest,
          newest,
          failed: Math.max(failed, step.ask),
        }
      const branches = {
        items: ["older"],
        current: `b${step.ask}`,
        whole: true,
      }
      const isLate = step.ask <= read.answered
      return {
        read: branchesAnswered(read, step.ask, branches),
        out: rest,
        newest: isLate ? newest : step.ask,
        failed,
      }
    },
    invariants: [
      {
        name: "the start is the newest answer's",
        check: ({ read, newest }) =>
          read.start === (newest === 0 ? undefined : `b${newest}`),
      },
      {
        name: "nothing is whole after a newer read failed",
        check: ({ read, newest, failed }) =>
          read.branches === undefined || read.branches?.whole === newest > failed,
      },
    ],
  })
  expect(result).toMatchObject({ ok: true, truncated: false })
})
