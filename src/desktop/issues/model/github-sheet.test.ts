import assert from "node:assert/strict"
import { describe, expect, it } from "vitest"
import {
  closedSheet,
  githubPollDelay,
  githubSheetOwesAsk,
  pollAfterLimitMs,
  pollMs,
  pollWhileRunningMs,
  stepGithubSheet,
  type GithubSheet,
  type GithubSheetEvent,
  type GithubRead,
} from "./github-sheet"

const target = { project: "gw:default", issueId: "iss_1" }

function read(readAt: number, extra: Partial<GithubRead> = {}): GithubRead {
  return {
    issueId: "iss_1",
    readAtMs: readAt,
    fresh: true,
    pullRequests: [],
    issues: [],
    truncated: false,
    ...extra,
  }
}

const run = (events: GithubSheetEvent[], from: GithubSheet = closedSheet) =>
  events.reduce(stepGithubSheet, from)

describe("the GitHub sheet", () => {
  it("loads, shows the newest answer and drops one for an older ask", () => {
    const sheet = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "asked", seq: 2 },
      { kind: "answered", seq: 2, read: read(20) },
      { kind: "answered", seq: 1, read: read(10) },
    ])
    expect(sheet.phase).toBe("fresh")
    expect(sheet.read?.readAtMs).toBe(20)
    expect(sheet.inflight).toBe(false)
  })

  it("never goes back to an older read", () => {
    const sheet = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "answered", seq: 1, read: read(20) },
      { kind: "asked", seq: 2 },
      { kind: "answered", seq: 2, read: read(10) },
    ])
    expect(sheet.read?.readAtMs).toBe(20)
    expect(sheet.phase).toBe("fresh")
  })

  it("drops what it shows when the read is refused, keeps it when GitHub is out of reach", () => {
    const shown = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "answered", seq: 1, read: read(20) },
      { kind: "asked", seq: 2 },
    ])
    expect(shown.phase).toBe("revalidating")
    const refused = stepGithubSheet(shown, {
      kind: "refused",
      seq: 2,
      code: "issue_source_not_connected",
    })
    expect(refused).toMatchObject({ phase: "refused", read: null })
    const out = stepGithubSheet(shown, {
      kind: "refused",
      seq: 2,
      code: "issue_source_unreachable",
    })
    expect(out).toMatchObject({ phase: "stale", read: shown.read })
  })

  it("says the rate limit holds it back when nothing is shown", () => {
    const sheet = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "refused", seq: 1, code: "issue_source_rate_limited" },
    ])
    expect(sheet.phase).toBe("rateLimited")
    const failed = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "refused", seq: 1, code: "issue_source_unreachable" },
    ])
    expect(failed.phase).toBe("failed")
  })

  it("shows a held read the gateway could not renew as stale", () => {
    const sheet = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "answered", seq: 1, read: read(20, { fresh: false, retryAtMs: 90 }) },
    ])
    expect(sheet.phase).toBe("stale")
  })

  it("owes one more ask for a change that comes while one is out", () => {
    const out = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "changed", target },
    ])
    expect(githubSheetOwesAsk(out)).toBe(false)
    const answered = stepGithubSheet(out, { kind: "answered", seq: 1, read: read(5) })
    expect(githubSheetOwesAsk(answered)).toBe(true)
    const other = stepGithubSheet(answered, {
      kind: "changed",
      target: { project: "gw:default", issueId: "iss_2" },
    })
    expect(other).toBe(answered)
    expect(stepGithubSheet(answered, { kind: "asked", seq: 2 }).again).toBe(false)
  })

  it("keeps counting asks across openings so an earlier opening's answer is dropped", () => {
    const sheet = run([
      { kind: "opened", target },
      { kind: "asked", seq: 1 },
      { kind: "closed" },
      { kind: "opened", target },
      { kind: "asked", seq: 2 },
      { kind: "answered", seq: 1, read: read(99) },
    ])
    expect(sheet).toMatchObject({ phase: "loading", read: null, seq: 2 })
  })

  it("polls every 30 seconds while the gateway says checks run, even past a failure or past the checks shown, else every 5 minutes, and waits out the limit", () => {
    const running = read(0, {
      pullRequests: [
        {
          reference: "o/r#1",
          title: "t",
          state: "open",
          roll: "failed",
          commits: 1,
          base: "main",
          reviewers: [],
          review: "none",
          checks: [
            { name: "a", state: "failed" },
            { name: "b", state: "queued" },
          ],
          checksTruncated: false,
          checking: true,
        },
      ],
    })
    const pull = running.pullRequests[0]!
    const unseen = read(0, {
      pullRequests: [
        {
          ...pull,
          roll: "running",
          checks: [{ name: "a", state: "passed" }],
          checksTruncated: true,
        },
      ],
    })
    const settled = read(0, {
      pullRequests: [{ ...pull, checking: false }],
    })
    const shown = (held: GithubRead | null, refusal: string | null = null) => ({
      read: held,
      refusal,
    })
    expect(githubPollDelay(shown(running), 0)).toBe(pollWhileRunningMs)
    expect(githubPollDelay(shown(unseen), 0)).toBe(pollWhileRunningMs)
    expect(githubPollDelay(shown(settled), 0)).toBe(pollMs)
    expect(githubPollDelay(shown(read(0)), 0)).toBe(pollMs)
    expect(githubPollDelay(shown(null), 0)).toBe(pollMs)
    expect(githubPollDelay(shown(read(0, { retryAtMs: 70_000 })), 10_000)).toBe(60_000)
    expect(githubPollDelay(shown(null, "issue_source_rate_limited"), 0)).toBe(
      pollAfterLimitMs,
    )
    expect(githubPollDelay(shown(read(0), "issue_source_rate_limited"), 0)).toBe(
      pollAfterLimitMs,
    )
  })
})

describe("every sequence of sheet events, to depth 7", () => {
  const codes = [
    "issue_source_not_connected",
    "issue_source_unreachable",
    "issue_source_rate_limited",
  ]
  function alphabet(sheet: GithubSheet): GithubSheetEvent[] {
    const events: GithubSheetEvent[] = [
      { kind: "opened", target },
      { kind: "closed" },
      { kind: "asked", seq: sheet.seq + 1 },
      { kind: "changed", target },
    ]
    for (const seq of [sheet.seq - 1, sheet.seq]) {
      if (seq < 1) continue
      for (const at of [10, 20]) events.push({ kind: "answered", seq, read: read(at) })
      for (const code of codes) events.push({ kind: "refused", seq, code })
    }
    return events
  }

  it("keeps the rules the model checks", () => {
    let frontier: { sheet: GithubSheet; peak: number }[] = [
      { sheet: closedSheet, peak: 0 },
    ]
    let checked = 0
    for (let depth = 0; depth < 7; depth += 1) {
      const next: typeof frontier = []
      for (const { sheet, peak } of frontier) {
        for (const event of alphabet(sheet)) {
          const after = stepGithubSheet(sheet, event)
          checked += 1
          if (after.phase === "refused")
            assert.equal(after.read, null, "a refused sheet must not hold a read")
          if (after.target === null)
            assert.equal(after.read, null, "a closed sheet must not hold a read")
          assert(after.seq >= sheet.seq, "the ask sequence must not go backwards")
          if (event.kind === "answered" && event.seq !== sheet.seq)
            assert.equal(
              after.read,
              sheet.read,
              "a mismatched answer must not replace the read",
            )
          const restarted = event.kind === "opened" || event.kind === "closed"
          const base = restarted || after.read === null ? 0 : peak
          if (after.read)
            assert(
              after.read.readAtMs >= base,
              "the shown read time must not go backwards",
            )
          if (event.kind === "changed" && sheet.target !== null)
            assert.equal(
              after.inflight || after.again,
              true,
              "an open sheet must not lose a change",
            )
          next.push({ sheet: after, peak: after.read ? after.read.readAtMs : 0 })
        }
      }
      frontier = next.slice(0, 20_000)
    }
    expect(checked).toBeGreaterThan(10_000)
  })
})
