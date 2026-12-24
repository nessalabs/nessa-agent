import type { IssueGithubPull, IssuesGetGithubResult } from "@nessa/client/internal"

const checkNames = [
  "Format and lint",
  "Unit tests",
  "Coverage gate",
  "Desktop stress",
  "Windows cross-check",
  "Docs build",
] as const
const seconds = [48, 372, 185, 581, 450, 62] as const

type Run = "passed" | "running" | "queued"

function checks(states: readonly Run[]): IssueGithubPull["checks"] {
  return checkNames.map((name, at) => ({
    name,
    state: states[at] ?? "passed",
    ...(states[at] === "passed" || states[at] === undefined
      ? { seconds: seconds[at] ?? 0 }
      : {}),
  }))
}

function pull(
  reference: string,
  fields: Partial<IssueGithubPull> & Pick<IssueGithubPull, "title">,
): IssueGithubPull {
  return {
    reference,
    state: "open",
    roll: "passed",
    commits: 1,
    base: "main",
    reviewers: [],
    review: "none",
    checks: checks([]),
    checksTruncated: false,
    checking: false,
    ...fields,
  }
}

export interface SampleGithubLinks {
  readonly pulls: readonly IssueGithubPull[]
  readonly issues: IssuesGetGithubResult["issues"]
}

export const sampleGithub: Readonly<Record<string, SampleGithubLinks>> = {
  "nessalabs/nessa-agent#1519": {
    pulls: [
      pull("nessalabs/nessa-agent#1519", {
        title: "Apply app ownership and grants to runtime resources",
        commits: 7,
        reviewers: ["Codex"],
        review: "commented",
        conflicts: false,
      }),
      pull("nessalabs/nessa_ui#172", {
        title: "Add a usage meter row for app limits",
        state: "merged",
        roll: "merged",
        commits: 2,
        mergedBy: "Claude",
        reviewers: ["Codex"],
        review: "approved",
        checks: [],
      }),
    ],
    issues: [
      {
        reference: "nessalabs/nessa-agent#1453",
        title: "Apply app ownership and grants to runtime resources and usage",
        closed: false,
      },
      { reference: "nessalabs/nessa-agent#1446", title: "Desktop apps", closed: false },
    ],
  },
  "nessalabs/nessa-agent#1532": {
    pulls: [
      pull("nessalabs/nessa-agent#1532", {
        title: "Make each Desktop gateway entry one state machine that owns its status",
        roll: "running",
        checking: true,
        commits: 4,
        conflicts: false,
        checks: checks(["passed", "passed", "passed", "running", "queued", "queued"]),
      }),
    ],
    issues: [
      {
        reference: "nessalabs/nessa-agent#1531",
        title: "Make each Desktop gateway entry one state machine that owns its status",
        closed: false,
      },
    ],
  },
  "nessalabs/nessa-agent#1296": {
    pulls: [
      pull("nessalabs/nessa-agent#1296", {
        title: "Declare two gateways the same person at pairing",
        state: "merged",
        roll: "merged",
        commits: 2,
        reviewers: ["Codex"],
        review: "approved",
        checks: [],
      }),
    ],
    issues: [
      {
        reference: "nessalabs/nessa-agent#893",
        title: "Declare two gateways the same person at pairing",
        closed: true,
      },
    ],
  },
}

export function sampleGithubRead(
  issueId: string,
  links: readonly string[],
  readAt: number,
): IssuesGetGithubResult {
  const pulls: IssueGithubPull[] = []
  const issues: IssuesGetGithubResult["issues"][number][] = []
  for (const link of links) {
    const known = sampleGithub[link]
    if (known) {
      pulls.push(...known.pulls)
      issues.push(...known.issues)
    } else {
      issues.push({ reference: link, title: link.replace(/^.*\//, ""), closed: false })
    }
  }
  return {
    issueId,
    readAtMs: readAt,
    fresh: true,
    pullRequests: pulls,
    issues,
    truncated: false,
  }
}
