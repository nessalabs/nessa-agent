/**
 * Boots the desktop window on a seeded in-memory workspace (#595).
 *
 * The page query is `seededWorkspaceSpec`'s. This module publishes the
 * builder's report and the module URL, then hands `inMemorySource` the
 * built index. It does not open a gateway and it does not call
 * `conversation.list`.
 */
import {
  inMemorySource,
  learnFixtureAgents,
  seededWorkspace,
  seededWorkspaceSpec,
  SeededWorkspaceRefusal,
} from "./workspace/sample"
import type { WorkspaceSource } from "./workspace"
import type { SessionSummary, WorkspaceIndex } from "./workspace/model/workspace-index"
import type { Transcript } from "./workspace/model/transcript"
import type { IssuesSource } from "./issues/application/ports"
import { sampleIssues } from "./issues/adapters/in-memory/sample-issues"

export interface SeededWindow {
  readonly workspace: WorkspaceSource
  readonly now: () => number
  /** The seeded desktop project's issues; `issues=N` adds N more for the board's scale checks. */
  readonly issues: IssuesSource
}

function schedule(now: () => number) {
  return {
    now,
    after: (ms: number, run: () => void) => {
      const timer = window.setTimeout(run, ms)
      return () => window.clearTimeout(timer)
    },
  }
}

/** The workspace and clock for a seeded page. A refusal is written on the document and rethrown. */
export function seededWindow(search: string): SeededWindow {
  learnFixtureAgents()
  try {
    const spec = seededWorkspaceSpec(search)
    if (!spec) throw new SeededWorkspaceRefusal("seed")
    const built = seededWorkspace(spec)
    document.documentElement.dataset.uiRevision = import.meta.url
    document.documentElement.dataset.seededReport = JSON.stringify(built.report)
    const now = () => spec.now
    const coordinated = new URLSearchParams(search).has("coordinators")
    const planned = new URLSearchParams(search).has("plan")
    const nudged = new URLSearchParams(search).has("nudge")
    return {
      workspace: inMemorySource(schedule(now), {
        index: coordinated ? withCoordinators(built.index) : built.index,
        transcripts: nudged
          ? withNudge(built.transcripts)
          : planned
            ? withPlan(built.transcripts)
            : new Map(built.transcripts),
      }),
      now,
      issues: sampleIssues(now, {
        projectIds: ["load-desktop"],
        count: issueCount(new URLSearchParams(search).get("issues")),
      }),
    }
  } catch (error) {
    if (error instanceof SeededWorkspaceRefusal)
      document.documentElement.dataset.seededRefusal = error.reason
    throw error
  }
}

const PLANNED = "seeded-plan"

function withPlan(transcripts: ReadonlyMap<string, Transcript>): Map<string, Transcript> {
  const next = new Map(transcripts)
  const [id, transcript] =
    [...transcripts].find(([, each]) => each.messages.length > 1) ?? []
  if (id === undefined || transcript === undefined) return next
  const reply = transcript.messages.findIndex((message) => message.role === "agent")
  next.set(id, {
    ...transcript,
    messages: transcript.messages.map((message, index) =>
      index === reply
        ? {
            ...message,
            parts: [...message.parts, { kind: "plan", executionId: PLANNED }],
          }
        : message,
    ),
    plan: {
      version: `${PLANNED}/1`,
      executionId: PLANNED,
      running: true,
      steps: [
        { text: "Read the failing test", status: "done" },
        {
          text: "Find where the row is built",
          status: "skipped",
          note: "The test already names it",
        },
        { text: "Write the fix", status: "in_progress" },
        { text: "Run the narrow test", status: "pending" },
        { text: "Run the whole file", status: "pending" },
        { text: "Check the other callers", status: "pending" },
        { text: "Write the summary", status: "pending" },
      ],
    },
  })
  return next
}

/**
 * The first long chat with a Nessa nudge after its next-to-last reply
 * (`nudge` in the query), inside the part of the chat a window opens on.
 */
function withNudge(
  transcripts: ReadonlyMap<string, Transcript>,
): Map<string, Transcript> {
  const next = new Map(transcripts)
  const [id, transcript] =
    [...transcripts].find(([, each]) => each.messages.length > 1) ?? []
  if (id === undefined || transcript === undefined) return next
  const replies = transcript.messages.flatMap((message, index) =>
    message.role === "agent" ? [index] : [],
  )
  const reply = replies.at(-2) ?? replies.at(-1) ?? -1
  const at = transcript.messages[reply]?.at ?? 0
  next.set(id, {
    ...transcript,
    messages: transcript.messages.flatMap((message, index) =>
      index === reply
        ? [
            message,
            { id: "nudge-seeded", role: "user", at, parts: [], nudge: ["report.md"] },
          ]
        : [message],
    ),
  })
  return next
}

function withCoordinators(index: WorkspaceIndex): WorkspaceIndex {
  const last = index.channels[index.channels.length - 1]?.id
  return {
    ...index,
    channels: index.channels.map((channel) => {
      const newest = index.sessions
        .filter((session) => session.channelId === channel.id)
        .reduce<SessionSummary | undefined>(
          (best, session) =>
            best && best.updatedAt >= session.updatedAt ? best : session,
          undefined,
        )
      const coordinatorConversationId =
        channel.id === last || !newest ? `${channel.id}-coordinator` : newest.id
      return { ...channel, coordinatorConversationId, coordinatorOn: true }
    }),
  }
}

/** How many seeded issues a page asks for: a whole number up to 20,000, else none. */
function issueCount(value: string | null): number {
  if (value === null || !/^\d{1,5}$/.test(value)) return 0
  return Math.min(Number(value), 20_000)
}
