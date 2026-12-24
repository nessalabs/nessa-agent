import type { IssueStatus } from "@nessa/client/internal"
import type { IssuesSource } from "../../application/ports"
import { inMemoryIssues, type InMemoryIssues } from "./in-memory-issues"

const samples: readonly {
  title: string
  status: IssueStatus
  lead?: string
  labels?: string[]
  description?: string
  comment?: string
  question?: { readonly body: string; readonly decisionId: string }
  github?: string[]
}[] = [
  {
    title: "Decide whether the intro sound plays on first launch",
    status: "working",
    lead: "intro-sound",
    labels: ["onboarding"],
    description: "The first launch plays a short sound today, even in an office.",
    question: {
      body: "Should the intro sound play on first launch? It is quiet and plays once, but most first launches happen at work.",
      decisionId: "sample-intro-sound",
    },
  },
  {
    title: "Send RateLimit headers with every 429",
    status: "working",
    lead: "rate-limit",
    labels: ["gateway"],
    description: "Clients get 429s with no hint of when to retry.",
    question: {
      body: "Three places could own the count. I compared them; which one should?",
      decisionId: "sample-rate-limit",
    },
  },
  {
    title: "Cap how many panes a window splits into",
    status: "review",
    lead: "split-panes",
    labels: ["desktop"],
    question: {
      body: "How many panes should one window allow before splitting stops?",
      decisionId: "panes-cap",
    },
  },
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
  {
    title: "Apply app ownership and grants to runtime resources and usage",
    status: "review",
    lead: "app-ownership",
    labels: ["apps"],
    description:
      "An installed app's processes, files and usage belong to the app, and its grants limit them.",
    comment:
      "Limits are 32 running and 10,000 kept, per your note. Ready in nessalabs/nessa-agent#1519.",
    github: ["nessalabs/nessa-agent#1519"],
  },
  {
    title: "Make each Desktop gateway entry one state machine that owns its status",
    status: "working",
    lead: "gateway-entry",
    labels: ["desktop", "gateways"],
    github: ["nessalabs/nessa-agent#1532"],
  },
  {
    title: "Declare two gateways the same person at pairing",
    status: "done",
    labels: ["devices"],
    description: "Add device can say a new gateway belongs to the same person.",
    github: ["nessalabs/nessa-agent#1296"],
  },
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
      external: (sample.github ?? []).map((reference) => ({
        source: "github" as const,
        reference,
      })),
      ...(sample.lead
        ? { lead: { sessionId: sample.lead, startedAtMs: 1_700_000_000_000 } }
        : {}),
    })
    if (sample.comment) gateway.touch(issue.issueId, { comment: sample.comment })
    if (sample.question) gateway.touch(issue.issueId, { question: sample.question })
  }
  for (let i = 0; i < count; i += 1) {
    gateway.seed({
      projectId,
      title: `Seeded issue ${i + 1}`,
      status: columns[i % columns.length] ?? "backlog",
    })
  }
}

const family = {
  parent: {
    title:
      "Gateways everywhere: headless nessa-server on remote and cloud VMs, and multi-gateway Desktop",
    lead: "gateways-everywhere",
    labels: ["gateways", "cloud box", "desktop"],
    description:
      'Desktop should be a client that connects to any number of gateways: the local one, a Boat Cloud Box, an Agent37 box, or a headless `nessa-server` on any VM. "Run on both" means the client is connected to several gateways at once, the way a mail app holds several accounts.',
  },
  children: [
    {
      title: "Adopt Sync Engine’s persistent LAN/relay session for paired-device reads",
      status: "working",
      lead: "lan-relay",
    },
    {
      title: "Make each Desktop gateway entry one state machine that owns its status",
      status: "working",
      lead: "entry-machine",
    },
    {
      title: "Cloud Box gateway VM image: ship nessa-server and its bootstrap helper",
      status: "working",
      lead: "box-image",
    },
    { title: "Offer Agent37 as a Cloud Box beside Boat", status: "todo" },
  ],
  closedLongAgo: {
    title: "Declare two gateways the same person at pairing",
    lead: "same-person",
  },
} as const

const lead = (threadId: string) => ({
  lead: { sessionId: threadId, startedAtMs: 1_700_000_000_000 },
})

export function seedFamily(
  gateway: InMemoryIssues,
  projectId: string,
  past: (run: () => void) => void,
): void {
  const parent = gateway.seed({
    projectId,
    title: family.parent.title,
    status: "working",
    priority: "high",
    labels: [...family.parent.labels],
    description: family.parent.description,
    ...lead(family.parent.lead),
  })
  past(() =>
    gateway.seed({
      projectId,
      title: family.closedLongAgo.title,
      status: "done",
      parentId: parent.issueId,
      ...lead(family.closedLongAgo.lead),
    }),
  )
  for (const child of family.children)
    gateway.seed({
      projectId,
      title: child.title,
      status: child.status,
      parentId: parent.issueId,
      ...("lead" in child ? lead(child.lead) : {}),
    })
}

export function sampleIssues(
  now: () => number,
  options: { projectIds?: readonly string[]; count?: number } = {},
): IssuesSource & { readonly store: InMemoryIssues } {
  let back = 0
  const store = inMemoryIssues({ now: () => now() - back })
  const past = (run: () => void) => {
    back = 40 * 24 * 60 * 60 * 1000
    run()
    back = 0
  }
  for (const projectId of options.projectIds ?? ["gateway", "desktop-app"]) {
    seedIssues(store, projectId, options.count)
    seedFamily(store, projectId, past)
  }
  return { store, gateway: (gatewayId) => (gatewayId === "local" ? store : undefined) }
}
