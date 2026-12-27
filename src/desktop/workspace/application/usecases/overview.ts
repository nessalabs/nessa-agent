import {
  agentsGlance,
  inGroup,
  readingOrder,
  type AgentsGroup,
} from "../../model/overview/agents-glance"
import type { AgentsFilter } from "../../model/overview/filter"
import { isOverviewTerminalAgent, terminalOverviewGroup } from "../../model/terminal"
import {
  entry,
  keepShownFailures,
  listedSessions,
  sessionOf,
  type WorkspaceState,
} from "../workspace-state"

export function selectInOverview(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const listed =
    sessionOf(state, sessionId) !== undefined ||
    (() => {
      const terminal = entry(state.terminals, sessionId)
      return terminal !== undefined && isOverviewTerminalAgent(terminal)
    })()
  if (!listed || state.overview.selected === sessionId) return state
  return keepShownFailures({
    ...state,
    overview: { ...state.overview, selected: sessionId },
  })
}

export function filterOverview(
  state: WorkspaceState,
  { filter }: { filter: AgentsFilter },
): WorkspaceState {
  return keepShownFailures({ ...state, overview: { ...state.overview, filter } })
}

export function showOverviewGroup(
  state: WorkspaceState,
  { group }: { group: AgentsGroup | null },
): WorkspaceState {
  if (state.overview.group === group) return state
  const { selected } = state.overview
  const chosenSession = selected === null ? undefined : sessionOf(state, selected)
  const chosenTerminal =
    selected === null || chosenSession !== undefined
      ? undefined
      : entry(state.terminals, selected)
  const kept =
    (chosenSession !== undefined && inGroup(chosenSession, group)) ||
    (chosenTerminal !== undefined &&
      isOverviewTerminalAgent(chosenTerminal) &&
      (group === null || terminalOverviewGroup(chosenTerminal) === group))
  return keepShownFailures({
    ...state,
    overview: {
      ...state.overview,
      group,
      selected: kept ? selected : null,
    },
  })
}

export function keepOverviewChoice(
  state: WorkspaceState,
  { now }: { now: number },
): WorkspaceState {
  if (state.content !== "agents") return state
  const { selected, filter, group } = state.overview
  const order = readingOrder(
    agentsGlance(listedSessions(state), [], {
      filter,
      group,
      now,
      looking: selected,
      terminals: Object.values(state.terminals),
    }),
  )
  if (selected !== null && order.includes(selected)) return state
  const first = order[0] ?? null
  if (first === selected) return state
  return keepShownFailures({ ...state, overview: { ...state.overview, selected: first } })
}
