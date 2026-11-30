/**
 * The sample window's issues: a handful in each of its projects named
 * (Gateway and desktop-app by default), each at a
 * different place on the board, some led by the sample's threads. With
 * `count`, that many more for the seeded window's scale checks
 * (`?seeded&issues=10000`), spread over the columns.
 */
import type { IssueStatus } from "@nessa/client"
import type { IssuesSource } from "../../application/ports"
import { inMemoryIssues, type InMemoryIssues } from "./in-memory-issues"

const samples: readonly {
  title: string
  status: IssueStatus
  lead?: string
  labels?: string[]
  description?: string
  comment?: string
}[] = [
  {
    title: "Retry flaky gateway tests until the cause is known",
    status: "working",
    lead: "retry-tests",
    labels: ["tests"],
    description: "Every flaky test names its cause before it is retried.",
    comment:
      "Plan: read the last 20 failures, group them by cause, then fix the biggest group.",
  },
  {
    title: "Survive a reconnect storm without losing a turn",
    status: "review",
    lead: "reconnect-storm",
    labels: ["gateway"],
    description: "A gateway that restarts 50 times in a minute keeps every turn.",
    comment: "The storm test passes 20 runs in a row. Ready for review.",
  },
  {
    title: "Keep command order across a steer",
    status: "working",
    lead: "command-order",
    labels: ["conversations"],
  },
  { title: "Show when a Cloud Box is waking", status: "todo", labels: ["cloud"] },
  { title: "Add a gateway health page to Settings", status: "todo" },
  { title: "Explain pairing codes in plain words", status: "backlog", labels: ["docs"] },
  { title: "Move the terminal resume setting into Terminal", status: "backlog" },
  { title: "Sign in with Boat", status: "done", labels: ["auth"] },
]

const columns: readonly IssueStatus[] = ["backlog", "todo", "working", "review", "done"]

export function seedIssues(gateway: InMemoryIssues, projectId: string, count = 0): void {
  for (const sample of samples) {
    const issue = gateway.seed({
      projectId,
      title: sample.title,
      status: sample.status,
      labels: sample.labels ?? [],
      description: sample.description ?? "",
      ...(sample.lead
        ? { lead: { threadId: sample.lead, startedAt: 1_700_000_000_000 } }
        : {}),
    })
    if (sample.comment) gateway.touch(issue.issueId, { comment: sample.comment })
  }
  for (let i = 0; i < count; i += 1) {
    gateway.seed({
      projectId,
      title: `Seeded issue ${i + 1}`,
      status: columns[i % columns.length] ?? "backlog",
    })
  }
}

export function sampleIssues(
  now: () => number,
  options: { projectIds?: readonly string[]; count?: number } = {},
): IssuesSource & { readonly store: InMemoryIssues } {
  const store = inMemoryIssues({ now })
  for (const projectId of options.projectIds ?? ["gateway", "desktop-app"])
    seedIssues(store, projectId, options.count)
  return { store, gateway: (gatewayId) => (gatewayId === "local" ? store : undefined) }
}
