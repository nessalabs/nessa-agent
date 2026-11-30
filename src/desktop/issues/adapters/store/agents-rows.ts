import { createSelector } from "@reduxjs/toolkit"
import type { Channel, SessionSummary } from "../../../workspace/model/workspace-index"
import { agentRows, type AgentRow, type AgentsFilter } from "../../model/agents-place"

type WithWorkspace = {
  workspace: {
    channels: readonly Channel[]
    sessions: Readonly<Record<string, SessionSummary | undefined>>
  }
}

export function chatOf(
  channels: readonly Channel[],
  sessions: Readonly<Record<string, SessionSummary | undefined>>,
  focused: string | null,
): string | null {
  if (focused === null) return null
  if (Object.hasOwn(sessions, focused)) return focused
  return channels.some((channel) => channel.coordinatorConversationId === focused)
    ? focused
    : null
}

const shape = (row: AgentRow) =>
  `${row.project}|${row.coordinatorId}|${row.group}|${row.updatedAt}|${row.unread}|${row.status}|${row.name}|${row.preview}`

function rowsFor(filter: AgentsFilter) {
  let last: readonly AgentRow[] = []
  return createSelector(
    [
      (state: WithWorkspace) => state.workspace.channels,
      (state: WithWorkspace) => state.workspace.sessions,
    ],
    (channels, sessions) => {
      const next = agentRows(channels, sessions, filter)
      const same =
        next.length === last.length &&
        next.every((row, index) => shape(row) === shape(last[index] as AgentRow))
      if (!same) last = next
      return last
    },
  )
}

const selectors: Record<AgentsFilter, ReturnType<typeof rowsFor>> = {
  all: rowsFor("all"),
  needsYou: rowsFor("needsYou"),
}

export function selectAgentRows(
  state: WithWorkspace,
  filter: AgentsFilter,
): readonly AgentRow[] {
  return selectors[filter](state)
}
