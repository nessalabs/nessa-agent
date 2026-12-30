import { describe, expect, it } from "vitest"
import { cardRows, pullWords } from "./card-rows"
import { emptyBook, factsOf, type ChatCode, type ChatPull } from "./chat-facts"

const unread = factsOf(emptyBook, "a")
const code = {
  kind: "repository",
  name: "app",
  github: "o/app",
  branch: "claude/fix",
  files: 6,
  additions: 212,
  deletions: 38,
  whole: true,
} as const satisfies ChatCode
const ready: ChatPull = {
  number: 214,
  url: "https://github.com/o/app/pull/214",
  state: "open",
  review: "approved",
  checks: "pass",
  runs: [{ name: "Unit tests", status: "pass" }],
  checksComplete: true,
  mergeable: "ready",
}
const advanced = { names: true, made: [] } as const
const simple = { names: false, made: [] } as const

describe("the rows of a chat’s card", () => {
  it("[CHATCARD-004|unit|code] names the repository, its branch and the lines changed", () => {
    expect(cardRows(unread, advanced)).toEqual([])
    expect(cardRows({ ...unread, code }, advanced)).toEqual([
      {
        kind: "code",
        repository: "app",
        branch: "claude/fix",
        lines: { additions: 212, deletions: 38 },
      },
    ])
    expect(cardRows({ ...unread, code: { ...code, files: 0 } }, advanced)).toEqual([
      { kind: "code", repository: "app", branch: "claude/fix", lines: null },
    ])
  })

  it("[CHATCARD-004|unit|simple] names neither in Simple mode", () => {
    for (const files of [0, 1, 6]) {
      const rows = cardRows({ ...unread, code: { ...code, files } }, simple)
      expect(JSON.stringify(rows)).not.toMatch(/app|claude/)
      expect(rows.map((row) => (row.kind === "changed" ? row.words : row.kind))).toEqual(
        files === 0 ? [] : [files === 1 ? "1 file changed" : `${files} files changed`],
      )
    }
  })

  it("[CHATCARD-004|unit|partial] gives no line counts when the changes were not all read", () => {
    const partial = { ...unread, code: { ...code, files: 2000, whole: false } }
    expect(cardRows(partial, advanced)).toEqual([
      { kind: "code", repository: "app", branch: "claude/fix", lines: null },
    ])
    expect(cardRows(partial, simple)).toEqual([
      { kind: "changed", words: "More than 2000 files changed", lines: null },
    ])
    expect(cardRows({ ...partial, code: { ...partial.code, files: 0 } }, simple)).toEqual(
      [{ kind: "changed", words: "Some files changed", lines: null }],
    )
  })

  it("[CHATCARD-004|unit|files] shows the newest files of a chat in no repository", () => {
    const made = ["a", "b", "c", "d"].map((name) => ({ file: name, name: `${name}.pdf` }))
    const rows = cardRows({ ...unread, code: { kind: "none" } }, { names: true, made })
    expect(rows.map((row) => row.kind === "file" && row.name)).toEqual([
      "a.pdf",
      "b.pdf",
      "c.pdf",
    ])
  })

  it("[CHATCARD-006|unit|connect] offers GitHub only to a signed-out chat with a GitHub branch", () => {
    const pull = { kind: "signedOut" } as const
    const kinds = (each: ChatCode) =>
      cardRows({ ...unread, code: each, pull }, advanced).map((row) => row.kind)
    expect(kinds(code)).toEqual(["code", "connect"])
    expect(cardRows({ ...unread, gateway: "box", code, pull }, advanced).at(-1)).toEqual({
      kind: "connect",
      gateway: "box",
    })
    expect(kinds({ ...code, github: null })).toEqual(["code"])
    expect(kinds({ ...code, branch: null })).toEqual(["code"])
    expect(cardRows({ ...unread, code, failed: true }, advanced)).toHaveLength(1)
  })

  it("[CHATCARD-005|unit|words] says what matters most now", () => {
    const failing = { name: "Safari tests", status: "fail" } as const
    const cases: readonly [Partial<ChatPull>, string][] = [
      [{}, "Ready to merge"],
      [{ state: "merged", checks: "fail" }, "Merged"],
      [{ state: "closed" }, "Closed"],
      [{ state: "draft", checks: "fail" }, "Draft"],
      [
        { checks: "fail", runs: [failing], mergeable: "conflicts" },
        "Safari tests failed",
      ],
      [{ checks: "fail", runs: [failing, failing] }, "2 checks failed"],
      [{ checks: "fail", runs: [] }, "Checks failed"],
      [{ mergeable: "conflicts", checks: "pending" }, "Has conflicts"],
      [{ checks: "pending", mergeable: "blocked" }, "Checks running"],
      [{ review: "changes", mergeable: "blocked" }, "Changes requested"],
      [{ review: "required", mergeable: "blocked" }, "Waiting for review"],
      [{ mergeable: "blocked" }, "Open"],
      [{ checksComplete: false }, "Open"],
    ]
    for (const [more, words] of cases)
      expect(pullWords({ ...ready, ...more })).toBe(words)
  })

  it("[CHATCARD-005|unit|ready] says ready only when nothing is left to do", () => {
    for (const state of ["open", "draft", "merged", "closed"] as const)
      for (const review of ["required", "changes", "approved"] as const)
        for (const checks of ["pass", "fail", "pending"] as const)
          for (const checksComplete of [true, false])
            for (const mergeable of [
              "ready",
              "blocked",
              "conflicts",
              "checking",
            ] as const) {
              const pull = { ...ready, state, review, checks, checksComplete, mergeable }
              if (pullWords(pull) !== "Ready to merge") continue
              expect(pull).toMatchObject({
                state: "open",
                checks: "pass",
                checksComplete: true,
                mergeable: "ready",
              })
              expect(review).not.toBe("changes")
            }
  })

  it("[CHATCARD-005|unit|marks] counts the checks that are done", () => {
    const markOf = (more: Partial<ChatPull>) => {
      const pull = { kind: "found", pull: { ...ready, ...more } } as const
      const row = cardRows({ ...unread, code, pull }, advanced)[1]
      return row?.kind === "pull" ? row.mark : undefined
    }
    const runs = [
      { name: "a", status: "pass" },
      { name: "b", status: "pending" },
    ] as const
    expect(markOf({})).toEqual({ kind: "passed" })
    expect(markOf({ runs: [] })).toBeNull()
    expect(markOf({ checksComplete: false })).toBeNull()
    expect(markOf({ state: "merged", checks: "fail" })).toBeNull()
    expect(markOf({ state: "draft", checks: "fail" })).toEqual({ kind: "failed" })
    expect(markOf({ checks: "pending", runs })).toEqual({
      kind: "counted",
      done: 1,
      total: 2,
    })
    expect(markOf({ checks: "pending", runs, checksComplete: false })).toEqual({
      kind: "running",
    })
  })
})
