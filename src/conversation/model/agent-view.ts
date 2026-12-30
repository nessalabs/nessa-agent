import { clockOnClient, type TimerFacts, type ViewClock } from "./view-timer"

export type AgentViewAction = { id: string; label: string; answer: string }

export type MessageDraft = { to: string; subject?: string; text: string }

export type AgentView = {
  viewId: string
  version: string
  state: "open" | "answered" | "ended"
  pressed?: string
  kind: "message" | "timer"
  message?: MessageDraft
  timer?: TimerFacts
  clock?: ViewClock
  actions?: AgentViewAction[]
  fallback: string
}

export const viewsOnClient = (
  views: readonly AgentView[],
  serverNowMs: number,
  receivedAtMs: number,
): AgentView[] =>
  views.map((view) =>
    view.clock === undefined
      ? view
      : { ...view, clock: clockOnClient(view.clock, serverNowMs, receivedAtMs) },
  )

const sameClock = (a: ViewClock | undefined, b: ViewClock | undefined): boolean =>
  a?.revision === b?.revision &&
  (a?.openUntilMs === undefined) === (b?.openUntilMs === undefined)

export type ViewPress = { viewId: string; version: string; action: string }

export const pressOn = (view: AgentView, action: string): ViewPress => ({
  viewId: view.viewId,
  version: view.version,
  action,
})

export function pressOnItsWay(
  view: AgentView,
  sent: readonly ViewPress[],
): string | undefined {
  if (view.state !== "open") return undefined
  return sent.find(
    (press) => press.viewId === view.viewId && press.version === view.version,
  )?.action
}

export const pressedLabel = (view: AgentView): string | undefined =>
  view.actions?.find((action) => action.id === view.pressed)?.label

export function sameAgentViews(
  a: readonly AgentView[] | undefined,
  b: readonly AgentView[] | undefined,
): boolean {
  if (a === b) return true
  if (a?.length !== b?.length) return false
  return !!a?.every((view, index) => {
    const other = b?.[index]
    return (
      view.viewId === other?.viewId &&
      view.version === other.version &&
      view.state === other.state &&
      view.pressed === other.pressed &&
      sameClock(view.clock, other.clock)
    )
  })
}

export const VIEW_TOOLS = { server: "nessa-agents", tool: "show_view" } as const

export const isViewCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
  readonly status?: string
}): boolean =>
  tool.mcp?.server === VIEW_TOOLS.server &&
  tool.mcp.tool === VIEW_TOOLS.tool &&
  tool.status !== "failed"
