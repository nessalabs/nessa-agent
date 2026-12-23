import { describe, expect, it } from "vitest"
import {
  answeringTurns,
  retryCaption,
  retryCaptionText,
  retryChains,
  saidUnderMessage,
  showsTerminal,
  type RetryAttempt,
} from "./retry"

const statuses: RetryAttempt["status"][] = [
  "queued",
  "running",
  "completed",
  "cancelled",
  "failed",
  "injected",
  "unresolved",
]
const settled = new Set<RetryAttempt["status"]>(["failed", "cancelled", "unresolved"])

/** A chain of `length` tries: every earlier try failed with `error`, the last is `last`. */
function chain(
  length: number,
  last: RetryAttempt["status"],
  owed: boolean,
  error = "Provider overloaded (529).",
): RetryAttempt[] {
  return Array.from({ length }, (_, index) => ({
    executionId: index === 0 ? "root" : `resume-${index}`,
    ...(index === 0
      ? {}
      : {
          resumedFrom: index === 1 ? "root" : `resume-${index - 1}`,
          resumeAttempt: index,
        }),
    status: index === length - 1 ? last : "failed",
    ...(index === length - 1 && owed ? { retryOwed: true } : {}),
    error,
  }))
}

describe("retryChains", () => {
  it("gathers each successor at the turn it carries on, in order", () => {
    const turns = [
      { executionId: "a", status: "completed" },
      { executionId: "b", status: "failed" },
      { executionId: "c", status: "completed" },
      { executionId: "r1", resumedFrom: "b", status: "failed" },
      { executionId: "r2", resumedFrom: "r1", status: "completed" },
    ] satisfies RetryAttempt[]
    expect(
      retryChains(turns).map((each) => each.map((turn) => turn.executionId)),
    ).toEqual([["a"], ["b", "r1", "r2"], ["c"]])
  })

  it("starts a chain at a successor whose turn the view does not list", () => {
    const turns = [
      { executionId: "r2", resumedFrom: "r1", status: "failed" },
      { executionId: "r3", resumedFrom: "r2", status: "running" },
    ] satisfies RetryAttempt[]
    expect(retryChains(turns).map((each) => each.length)).toEqual([2])
  })

  it("keeps every turn exactly once, whatever the order", () => {
    const turns = [
      { executionId: "x", status: "failed" },
      { executionId: "y", resumedFrom: "missing", status: "failed" },
      { executionId: "z", resumedFrom: "x", status: "failed" },
      { executionId: "w", resumedFrom: "y", status: "completed" },
    ] satisfies RetryAttempt[]
    const folded = retryChains(turns).flat()
    expect(folded.map((turn) => turn.executionId).sort()).toEqual(["w", "x", "y", "z"])
  })
})

describe("retryCaption, over every chain of up to four tries", () => {
  for (let length = 1; length <= 4; length++)
    for (const last of statuses)
      for (const owed of [false, true]) {
        if (owed && !settled.has(last)) continue
        it(`${length} tries, last ${last}${owed ? ", owed" : ""}`, () => {
          const tries = chain(length, last, owed)
          const caption = retryCaption(tries, owed ? 10_000 : undefined)
          // A first try that did not fail and will not be sent again has no caption.
          if (length === 1 && !owed && last !== "failed") {
            expect(caption).toBeUndefined()
            expect(showsTerminal(tries)).toBe(true)
            return
          }
          expect(caption).toBeDefined()
          if (!caption) return
          // A retry that waits hides the reply's failure; it is said once, above.
          expect(showsTerminal(tries)).toBe(!owed)
          const failedErrors = tries.some((each) => each.status === "failed")
          // Each different reason once, never one per try.
          expect(caption.errors).toEqual(
            failedErrors ? ["Provider overloaded (529)."] : [],
          )
          if (owed) {
            expect(caption).toMatchObject({
              phase: "waiting",
              tries: length + 1,
              atMs: 10_000,
            })
            return
          }
          const phase =
            last === "queued" || last === "running"
              ? "running"
              : last === "completed" || last === "injected"
                ? "recovered"
                : last === "failed"
                  ? "failed"
                  : "stopped"
          expect(caption).toMatchObject({ phase, tries: length })
        })
      }

  it("says a chain was not sent, and hides how its last try ended", () => {
    const unsent: RetryAttempt = {
      executionId: "root",
      status: "cancelled",
      notSent: true,
    }
    const caption = retryCaption([unsent])
    expect(caption).toEqual({ phase: "unsent", tries: 1, errors: [] })
    expect(caption && retryCaptionText(caption, 0)).toBe("Not sent")
    expect(saidUnderMessage(caption)).toBe(true)
    expect(saidUnderMessage(retryCaption(chain(2, "cancelled", false)))).toBe(false)
  })

  it("counts a chain's tries from its newest try when the view lists only part of it", () => {
    const tries = chain(4, "failed", false).slice(2)
    expect(retryCaption(tries)).toMatchObject({ phase: "failed", tries: 4 })
    expect(retryCaption(tries.slice(1))).toMatchObject({ phase: "failed", tries: 4 })
    expect(showsTerminal(tries.slice(1))).toBe(true)
  })

  it("lists two different reasons once each, oldest first", () => {
    const tries = chain(3, "failed", false)
    const mixed = [
      { ...tries[0]!, error: "Lost the connection." },
      { ...tries[1]!, error: "Provider overloaded (529)." },
      { ...tries[2]!, error: "Lost the connection." },
    ]
    expect(retryCaption(mixed)?.errors).toEqual([
      "Lost the connection.",
      "Provider overloaded (529).",
    ])
  })
})

describe("retryCaptionText", () => {
  it("says each phase in a few words", () => {
    expect(
      retryCaptionText({ phase: "waiting", tries: 2, atMs: 5_000, errors: [] }, 0),
    ).toBe("Retrying in 5 s · try 2")
    expect(
      retryCaptionText({ phase: "waiting", tries: 3, atMs: 90_000, errors: [] }, 0),
    ).toBe("Retrying in 2 min · try 3")
    expect(retryCaptionText({ phase: "waiting", tries: 2, errors: [] }, 0)).toBe(
      "Retrying soon · try 2",
    )
    expect(retryCaptionText({ phase: "waiting", tries: 2, atMs: 5, errors: [] }, 9)).toBe(
      "Retrying soon · try 2",
    )
    expect(retryCaptionText({ phase: "running", tries: 2, errors: [] }, 0)).toBe(
      "Retrying · try 2",
    )
    expect(retryCaptionText({ phase: "recovered", tries: 2, errors: [] }, 0)).toBe(
      "Retried 1 time",
    )
    expect(retryCaptionText({ phase: "recovered", tries: 3, errors: [] }, 0)).toBe(
      "Retried 2 times",
    )
    expect(retryCaptionText({ phase: "failed", tries: 4, errors: [] }, 0)).toBe(
      "Failed after 4 tries",
    )
    expect(retryCaptionText({ phase: "failed", tries: 1, errors: [] }, 0)).toBe("Failed")
  })
})

describe("answeringTurns", () => {
  type Steered = RetryAttempt & { steeringTarget?: string }
  const answering = (turns: Steered[], at: string) => {
    const chains = retryChains(turns)
    const own = chains.find((c) => c.some((t) => t.executionId === at)) ?? []
    return answeringTurns(chains, own)
  }

  it("[ARTIFACT-020] follows a steered input to the turn it joined", () => {
    const running: Steered[] = [
      { executionId: "run", status: "running" },
      { executionId: "ask", status: "injected", steeringTarget: "run" },
    ]
    expect(answering(running, "ask")).toEqual({
      executions: ["ask", "run"],
      ended: false,
    })
    const done: Steered[] = [
      { executionId: "run", status: "completed" },
      { executionId: "ask", status: "injected", steeringTarget: "run" },
    ]
    expect(answering(done, "ask")).toEqual({ executions: ["ask", "run"], ended: true })
  })

  it("[ARTIFACT-020] says nothing when the receiving turn is not listed", () => {
    expect(
      answering(
        [{ executionId: "ask", status: "injected", steeringTarget: "gone" }],
        "ask",
      ),
    ).toBeUndefined()
  })

  it("[ARTIFACT-020] keeps an input working while a retry is owed", () => {
    expect(
      answering([{ executionId: "ask", status: "failed", retryOwed: true }], "ask"),
    ).toEqual({ executions: ["ask"], ended: false })
    expect(answering([{ executionId: "ask", status: "failed" }], "ask")).toEqual({
      executions: ["ask"],
      ended: true,
    })
  })
})
