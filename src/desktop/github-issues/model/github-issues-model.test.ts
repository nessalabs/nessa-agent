import { describe, expect, it } from "vitest"
import {
  bucketOf,
  findLinkedIssue,
  findLinkedPull,
  formatAge,
  formatDuration,
  fromGatewayFeed,
  groupItems,
  initialsOf,
  issueFilterFields,
  matchesFilters,
  pullFilterFields,
  sortItems,
  toggleFilterValue,
} from "./github-issues-model"

const now = 1_797_126_000_000
const hour = 3_600_000

const sample = fromGatewayFeed({
  viewerLogin: "saurav",
  repositories: ["nessalabs/pulse", "nessalabs/nessa-agent"],
  issues: [
    {
      number: 142,
      repository: "nessalabs/pulse",
      title: "Health plugin crashes when sensor stream reconnects",
      body: "Re-subscribes twice on reconnect.",
      state: "open",
      labels: ["bug", "performance"],
      assignee: "saurav",
      author: "maya",
      comments: 6,
      linkedPr: "nessalabs/pulse#21",
      createdAtMs: now - 30 * hour,
      updatedAtMs: now - 2 * hour,
      url: "https://github.com/nessalabs/pulse/issues/142",
    },
    {
      number: 109,
      repository: "nessalabs/nessa-agent",
      title: "Memory leak in long-lived MCP connections",
      body: "Heap grows ~40MB/hour.",
      state: "open",
      labels: ["bug", "mcp"],
      author: "leo",
      comments: 7,
      createdAtMs: now - 90 * hour,
      updatedAtMs: now - 4 * hour,
      url: "https://github.com/nessalabs/nessa-agent/issues/109",
    },
  ],
  pullRequests: [
    {
      number: 21,
      repository: "nessalabs/pulse",
      title: "Feature/health plugin",
      body: "Fixes #142",
      state: "open",
      review: "required",
      reviewers: ["saurav", "maya"],
      checks: "pass",
      checkRuns: [
        { name: "Build", status: "pass", detail: "Successful", durationSeconds: 72 },
      ],
      author: "ava",
      branch: "feature/health-plugin",
      base: "main",
      additions: 13756,
      deletions: 355,
      linkedIssue: 142,
      hasConflicts: true,
      comments: 11,
      labels: ["plugin"],
      createdAtMs: now - 30 * hour,
      updatedAtMs: now - hour,
      url: "https://github.com/nessalabs/pulse/pull/21",
    },
    {
      number: 66,
      repository: "nessalabs/nessa-agent",
      title: "Stream inbox tokens via SSE",
      body: "Swaps polling for SSE.",
      state: "open",
      review: "required",
      reviewers: ["maya"],
      checks: "pending",
      checkRuns: [],
      author: "saurav",
      branch: "feat/inbox-sse",
      base: "main",
      additions: 390,
      deletions: 120,
      hasConflicts: false,
      comments: 2,
      labels: ["enhancement"],
      createdAtMs: now - 10 * hour,
      updatedAtMs: now - 8 * hour,
      url: "https://github.com/nessalabs/nessa-agent/pull/66",
    },
    {
      number: 64,
      repository: "nessalabs/nessa-agent",
      title: "Detach MCP listeners on tool refresh",
      body: "WIP",
      state: "draft",
      review: "required",
      reviewers: [],
      checks: "pending",
      checkRuns: [],
      author: "maya",
      branch: "fix/mcp-listener-leak",
      base: "main",
      additions: 46,
      deletions: 12,
      hasConflicts: false,
      comments: 1,
      labels: ["bug"],
      createdAtMs: now - 4 * hour,
      updatedAtMs: now - 3 * hour,
      url: "https://github.com/nessalabs/nessa-agent/pull/64",
    },
  ],
  truncated: false,
  fetchedAtMs: now,
})

describe("github-issues-model", () => {
  it("buckets PRs by review state and viewer login", () => {
    expect(bucketOf(sample.pulls[0]!, "saurav")).toBe("review")
    expect(bucketOf(sample.pulls[1]!, "saurav")).toBe("yours")
    expect(bucketOf(sample.pulls[2]!, "saurav")).toBe("drafts")
  })

  it("filters issues by search query and multi-value fields", () => {
    const fields = issueFilterFields(sample.issues)
    let filters = toggleFilterValue({}, "label", "mcp")
    expect(
      sample.issues
        .filter((i) => matchesFilters(i, "", filters, fields))
        .map((i) => i.number),
    ).toEqual([109])

    filters = toggleFilterValue(filters, "label", "performance")
    expect(
      sample.issues
        .filter((i) => matchesFilters(i, "sensor", filters, fields))
        .map((i) => i.number),
    ).toEqual([142])
  })

  it("filters PRs by conflicts and reviewer", () => {
    const fields = pullFilterFields(sample.pulls, "saurav")
    const filters = toggleFilterValue({}, "conflicts", "yes")
    expect(
      sample.pulls
        .filter((p) => matchesFilters(p, "", filters, fields))
        .map((p) => p.number),
    ).toEqual([21])
  })

  it("sorts and groups items cleanly", () => {
    const byComments = sortItems(sample.issues, "comments")
    expect(byComments.map((i) => i.number)).toEqual([109, 142])

    const grouped = groupItems(sample.issues, "repo", "issue")
    expect(grouped.map(([name]) => name)).toEqual(["pulse", "nessa-agent"])
  })

  it("cross-links issues and pull requests", () => {
    expect(findLinkedPull(sample.issues[0]!, sample.pulls)?.number).toBe(21)
    expect(findLinkedIssue(sample.pulls[0]!, sample.issues)?.number).toBe(142)
  })

  it("formats ages, durations, and initials", () => {
    expect(formatAge(now - 2 * hour, now)).toBe("2h")
    expect(formatAge(now - 30 * hour, now)).toBe("1d")
    expect(formatDuration(72)).toBe("1m 12s")
    expect(formatDuration(24)).toBe("24s")
    expect(initialsOf("maya-reyes")).toBe("MR")
    expect(initialsOf("saurav")).toBe("SA")
  })
})
