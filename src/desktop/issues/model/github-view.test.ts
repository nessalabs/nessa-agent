import { describe, expect, it } from "vitest"
import {
  closedSheet,
  type GithubPull,
  type GithubRead,
  type GithubSheet,
} from "./github-sheet"
import {
  ageWords,
  checkTime,
  checksDone,
  chipShown,
  githubUrl,
  pullFooter,
  pullMeta,
  sheetCount,
  sheetNote,
} from "./github-view"

function pull(extra: Partial<GithubPull> = {}): GithubPull {
  return {
    reference: "nessalabs/nessa-agent#1519",
    title: "Apply",
    state: "open",
    roll: "passed",
    commits: 7,
    base: "main",
    reviewers: [],
    review: "none",
    checks: [],
    checksTruncated: false,
    checking: false,
    ...extra,
  }
}

function read(extra: Partial<GithubRead> = {}): GithubRead {
  return {
    issueId: "iss_1",
    readAt: 0,
    fresh: true,
    pullRequests: [],
    issues: [],
    truncated: false,
    ...extra,
  }
}

describe("the words the GitHub sheet shows", () => {
  it("says a pull request's repository, state and commits", () => {
    expect(pullMeta(pull())).toBe("nessa-agent#1519 · Open · 7 commits")
    expect(pullMeta(pull({ state: "merged", commits: 1 }))).toBe(
      "nessa-agent#1519 · Merged · 1 commit",
    )
  })

  it("says who reviewed and whether it conflicts with its base", () => {
    expect(
      pullFooter(pull({ review: "commented", reviewers: ["Codex"], conflicts: false })),
    ).toBe("Codex reviewed · No conflicts with main")
    expect(pullFooter(pull({ conflicts: true }))).toBe(
      "Waiting for review · Conflicts with main",
    )
    expect(pullFooter(pull({ review: "approved", reviewers: ["a", "b", "c"] }))).toBe(
      "a and 2 more approved",
    )
    expect(
      pullFooter(pull({ state: "merged", mergedBy: "Claude", review: "approved" })),
    ).toBe("Merged by Claude after review")
    expect(pullFooter(pull({ state: "closed" }))).toBe("Closed without merging")
    expect(pullFooter(pull({ review: "unknown", conflicts: false }))).toBe(
      "No conflicts with main",
    )
    expect(pullFooter(pull({ state: "merged", review: "unknown" }))).toBe("Merged")
  })

  it("counts passed and skipped checks as done and times each check", () => {
    const checks: GithubPull["checks"] = [
      { name: "a", state: "passed", seconds: 48 },
      { name: "b", state: "skipped" },
      { name: "c", state: "running" },
      { name: "d", state: "queued" },
      { name: "e", state: "failed", seconds: 372 },
    ]
    expect(checksDone(pull({ checks }))).toBe(2)
    expect(checks.map(checkTime)).toEqual([
      "0m 48s",
      "skipped",
      "running",
      "queued",
      "6m 12s",
    ])
  })

  it("names the counts and links to GitHub only for a well formed reference", () => {
    expect(sheetCount(read({ pullRequests: [pull(), pull()], issues: [] }))).toBe(
      "2 pull requests, 0 issues",
    )
    expect(githubUrl("o/r#3", "pull")).toBe("https://github.com/o/r/pull/3")
    expect(githubUrl("javascript:x#3", "issues")).toBeNull()
  })

  it("shows the first pull request on the chip once read, else the first link", () => {
    expect(chipShown([], null)).toBeNull()
    expect(chipShown(["o/r#9", "o/r#10"], null)).toEqual({
      number: "#9",
      roll: null,
      more: 1,
    })
    const both = read({
      pullRequests: [pull({ roll: "running" }), pull()],
      issues: [{ reference: "o/r#1", title: "t", closed: false }],
    })
    expect(chipShown(["o/r#9"], both)).toEqual({
      number: "#1519",
      roll: "running",
      more: 2,
    })
  })

  it("does not count the GitHub issue a mirror stands for", () => {
    const own = "o/r#1"
    expect(chipShown([own], null, own)).toEqual({ number: "#1", roll: null, more: 0 })
    expect(chipShown([own, "o/r#9"], null, own)?.more).toBe(1)
    const mirrored = read({
      pullRequests: [pull()],
      issues: [
        { reference: own, title: "t", closed: false },
        { reference: "o/r#9", title: "u", closed: false },
      ],
    })
    expect(chipShown([own, "o/r#9"], mirrored, own)?.more).toBe(1)
    expect(chipShown([own, "o/r#9"], mirrored)?.more).toBe(2)
  })

  it("says how old a read is", () => {
    expect(ageWords(0, 30_000)).toBe("just now")
    expect(ageWords(0, 120_000)).toBe("2m ago")
    expect(ageWords(0, 3 * 3_600_000)).toBe("3h ago")
    expect(ageWords(0, 50 * 3_600_000)).toBe("2d ago")
  })

  it("offers to connect only when the sign-in is missing and retry only when out of reach", () => {
    const at = (sheet: Partial<GithubSheet>) => sheetNote({ ...closedSheet, ...sheet }, 0)
    expect(at({ phase: "fresh" })).toBeNull()
    expect(at({ phase: "refused", refusal: "issue_source_not_connected" })).toMatchObject(
      {
        connect: true,
        retry: false,
      },
    )
    expect(at({ phase: "refused", refusal: "issue_not_permitted" })).toMatchObject({
      connect: false,
    })
    expect(at({ phase: "failed" })).toMatchObject({ retry: true })
    expect(
      at({ phase: "stale", read: read(), refusal: "issue_source_unreachable" }),
    ).toMatchObject({ retry: true })
    expect(at({ phase: "stale", read: read({ retryAt: 5 }) })).toMatchObject({
      retry: false,
    })
  })
})
