import type { Channel, SessionSummary } from "../../workspace/model/workspace-index"
import {
  groupOf,
  agentsGroups,
  type AgentsGroup,
} from "../../workspace/model/overview/agents-glance"

export type AgentsFilter = "all" | "needsYou"

export interface AgentRow {
  readonly project: string
  readonly name: string
  readonly coordinatorId: string
  readonly begun: boolean
  readonly group: AgentsGroup
  readonly status: SessionSummary["status"] | null
  readonly unread: boolean
  readonly preview: string
  readonly updatedAt: number
}

const groupRank = Object.fromEntries(
  agentsGroups.map((group, index) => [group, index]),
) as Record<AgentsGroup, number>

export function agentRows(
  channels: readonly Channel[],
  sessions: Readonly<Record<string, SessionSummary | undefined>>,
  filter: AgentsFilter,
): readonly AgentRow[] {
  const rows: AgentRow[] = []
  for (const channel of channels) {
    const coordinatorId = channel.coordinatorConversationId
    if (channel.coordinatorOn === false || coordinatorId === undefined) continue
    const session = Object.hasOwn(sessions, coordinatorId)
      ? sessions[coordinatorId]
      : undefined
    const row: AgentRow = session
      ? {
          project: channel.id,
          name: channel.name,
          coordinatorId,
          begun: true,
          group: groupOf(session),
          status: session.status,
          unread: session.unread,
          preview: session.preview,
          updatedAt: session.updatedAt,
        }
      : {
          project: channel.id,
          name: channel.name,
          coordinatorId,
          begun: false,
          group: "earlier",
          status: null,
          unread: false,
          preview: "",
          updatedAt: 0,
        }
    if (filter === "needsYou" && row.group !== "needsYou") continue
    rows.push(row)
  }
  return rows.sort(
    (a, b) =>
      groupRank[a.group] - groupRank[b.group] ||
      b.updatedAt - a.updatedAt ||
      a.name.localeCompare(b.name) ||
      (a.project < b.project ? -1 : a.project > b.project ? 1 : 0),
  )
}

export function currentRow(
  rows: readonly AgentRow[],
  focused: string | null,
): string | null {
  if (focused === null) return null
  return rows.find((row) => row.coordinatorId === focused)?.project ?? null
}

export function showsChat(narrow: boolean, chosen: boolean, focused: string | null) {
  return !narrow || (chosen && focused !== null)
}

export const agentsNarrowWidth = 760
