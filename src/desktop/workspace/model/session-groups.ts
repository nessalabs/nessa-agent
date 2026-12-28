import {
  agentName,
  agentOf,
  byRecency,
  modelName,
  type SessionStatus,
  type SessionSummary,
} from "./workspace-index"
import type { ComposerModel } from "../../model/composer-options"

export const statusLabels: Readonly<Record<SessionStatus, string>> = {
  "needs-you": "Needs you",
  running: "Running",
  idle: "Earlier",
}

const groupOrder: readonly SessionStatus[] = ["needs-you", "running", "idle"]

export interface SessionView {
  readonly channelId: string
  readonly query?: string
}

export function inView(session: SessionSummary, view: SessionView): boolean {
  return session.channelId === view.channelId
}

interface StatusGroup {
  readonly id: string
  readonly label: string
  readonly sessions: readonly SessionSummary[]
}

export function groupByStatus(
  sessions: readonly SessionSummary[],
  {
    runningFirst = true,
    coordinatorId,
  }: { runningFirst?: boolean; coordinatorId?: string } = {},
): StatusGroup[] {
  const all = [...sessions].sort(byRecency)
  const coordinator: StatusGroup = {
    id: "coordinator",
    label: "Coordinator",
    sessions: all.filter((session) => session.id === coordinatorId),
  }
  const sorted = all.filter((session) => session.id !== coordinatorId)
  const pinned: StatusGroup = {
    id: "pinned",
    label: "Pinned",
    sessions: sorted.filter((session) => session.pinned),
  }
  const newest = sorted.filter((session) => !session.pinned)
  const groups: StatusGroup[] = runningFirst
    ? groupOrder.map((status) => ({
        id: status,
        label: statusLabels[status],
        sessions: newest.filter((session) => session.status === status),
      }))
    : [
        {
          id: "needs-you",
          label: statusLabels["needs-you"],
          sessions: newest.filter((session) => session.status === "needs-you"),
        },
        {
          id: "rest",
          label: "Sessions",
          sessions: newest.filter((session) => session.status !== "needs-you"),
        },
      ]
  return [coordinator, pinned, ...groups].filter((group) => group.sessions.length > 0)
}

export function matchesSearch(
  session: SessionSummary,
  query: string,
  models: readonly ComposerModel[],
): boolean {
  const wanted = query.trim().toLowerCase()
  if (!wanted) return true
  return `${session.title} ${session.preview} ${modelName(session.model, models)} ${agentName(agentOf(session.model))}`
    .toLowerCase()
    .includes(wanted)
}

export const branchCap = 3

export function branchSessions(
  sessions: readonly SessionSummary[],
  { showAll, shown }: { showAll: boolean; shown: ReadonlySet<string> },
): { visible: SessionSummary[]; hidden: number } {
  const newest = [...sessions].sort(byRecency)
  const visible = showAll
    ? newest
    : newest.filter(
        (session, index) =>
          index < branchCap || shown.has(session.id) || session.status === "needs-you",
      )
  return { visible, hidden: newest.length - visible.length }
}

export interface ChannelActivity {
  readonly waiting: number
  readonly running: boolean
  readonly unread: boolean
}

export function channelActivity(sessions: readonly SessionSummary[]): ChannelActivity {
  return {
    waiting: sessions.filter((session) => session.status === "needs-you").length,
    running: sessions.some((session) => session.status === "running"),
    unread: sessions.some((session) => session.unread),
  }
}

export function statusCounts(sessions: readonly SessionSummary[]): {
  needsYou: number
} {
  return {
    needsYou: sessions.filter((session) => session.status === "needs-you").length,
  }
}
