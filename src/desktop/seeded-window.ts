import {
  inMemorySource,
  inMemoryTerminals,
  learnFixtureAgents,
  seededWorkspace,
  seededWorkspaceSpec,
  SeededWorkspaceRefusal,
} from "./workspace/sample"
import type { TerminalSource, WorkspaceSource } from "./workspace"
import type { SessionSummary, WorkspaceIndex } from "./workspace/model/workspace-index"
import type { Transcript } from "./workspace/model/transcript"
import type { IssuesSource } from "./issues/application/ports"
import { sampleIssues } from "./issues/adapters/in-memory/sample-issues"

export interface SeededWindow {
  readonly workspace: WorkspaceSource
  readonly now: () => number
  /** The seeded desktop project's issues; `issues=N` adds N more for the board's scale checks. */
  readonly issues: IssuesSource
  readonly terminals?: TerminalSource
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
    const screening = new URLSearchParams(search).has("screening")
    const nudged = new URLSearchParams(search).has("nudge")
    const commanded = new URLSearchParams(search).has("commands")
    return {
      workspace: inMemorySource(schedule(now), {
        index: coordinated
          ? withCoordinators(built.index)
          : screening
            ? withScreening(built.index, built.transcripts, spec.now)
            : built.index,
        transcripts: nudged
          ? withNudge(built.transcripts)
          : planned
            ? withPlan(built.transcripts)
            : commanded
              ? withCommands(built.transcripts)
              : new Map(built.transcripts),
      }),
      now,
      terminals: commanded ? inMemoryTerminals({ now }) : undefined,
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

const COMMANDS = [
  "Check what is installed:",
  "```bash\npnpm --version\n```",
  "Then run the tests that changed:",
  "```bash\npnpm vitest run src/export.test.ts\n```",
].join("\n\n")

function withCommands(
  transcripts: ReadonlyMap<string, Transcript>,
): Map<string, Transcript> {
  const next = new Map(transcripts)
  const [id, transcript] =
    [...transcripts].find(([, each]) => each.messages.length > 1) ?? []
  if (id === undefined || transcript === undefined) return next
  const reply = transcript.messages.map((message) => message.role).lastIndexOf("agent")
  next.set(id, {
    ...transcript,
    messages: transcript.messages
      .slice(0, reply + 1)
      .map((message, index) =>
        index === reply && message.role === "agent"
          ? { ...message, parts: [{ kind: "text", text: COMMANDS }] }
          : message,
      ),
  })
  return next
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
      index === reply && message.role === "agent"
        ? { ...message, plan: PLANNED }
        : message,
    ),
    plan: {
      version: `${PLANNED}/1`,
      turnId: PLANNED,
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

function withScreening(
  index: WorkspaceIndex,
  transcripts: ReadonlyMap<string, Transcript>,
  now: number,
): WorkspaceIndex {
  const [id] = [...transcripts].find(([, each]) => each.messages.length > 1) ?? []
  return {
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === id
        ? {
            ...session,
            ask: {
              askId: "seeded-screening",
              question: "Keep the old invoice layout for existing customers?",
              choices: [
                { label: "Keep it", consequence: "Old customers see the old layout." },
                { label: "Move everyone", consequence: "Everyone gets the new layout." },
              ],
              recommended: 1,
              reason: "One layout is less to test.",
              screeningDeadlineMs: now + 60_000,
            },
          }
        : session,
    ),
  }
}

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
