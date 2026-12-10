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
    return {
      workspace: inMemorySource(schedule(now), {
        index: coordinated ? withCoordinators(built.index) : built.index,
        transcripts: new Map(built.transcripts),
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
