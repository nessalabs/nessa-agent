import type { Flight } from "./flight"
import type { PullAsk } from "./pull-checks"
import { clockOnClient, type TimerFacts, type ViewClock } from "./view-timer"
import type { Weather } from "./weather"

export type AgentViewAction = {
  id: string
  label: string
  answer: string
  sends?: boolean
}

export type MessageDraft = {
  to: string
  address?: string
  subject?: string
  text: string
}

export type ToolName = "services" | "keys" | "database" | "api"

export type KeyAsk = { name: string; service: string; why: string }

export type ToolsAsk = { names: ToolName[]; why: string }

export type PageFile = { name: string; version: number; digest: string; size: number }

export type PageAsk = {
  artifactId: string
  title: string
  height: "short" | "medium" | "tall"
  file?: PageFile
}

export type FigureFacts = {
  value: string
  label: string
  period?: string
  source?: string
}

export type AgentView = {
  viewId: string
  version: string
  state: "open" | "answered" | "ended"
  pressed?: string
  words?: string
  kind:
    | "message"
    | "timer"
    | "key"
    | "page"
    | "checks"
    | "figure"
    | "weather"
    | "flight"
    | "tools"
  message?: MessageDraft
  timer?: TimerFacts
  clock?: ViewClock
  key?: KeyAsk
  page?: PageAsk
  checks?: PullAsk
  figure?: FigureFacts
  tools?: ToolsAsk
  weather?: Weather
  flight?: Flight
  actions?: AgentViewAction[]
  fallback: string
}

export const viewsOnClient = (
  views: readonly AgentView[],
  here: (serverMs: number) => number,
): AgentView[] =>
  views.map((view) =>
    view.clock === undefined ? view : { ...view, clock: clockOnClient(view.clock, here) },
  )

const sameClock = (a: ViewClock | undefined, b: ViewClock | undefined): boolean =>
  a?.revision === b?.revision &&
  (a?.openUntilMs === undefined) === (b?.openUntilMs === undefined)

export type ViewPress = {
  viewId: string
  version: string
  action: string
  words?: string
}

export const pressOn = (view: AgentView, action: string, words?: string): ViewPress => ({
  viewId: view.viewId,
  version: view.version,
  action,
  ...(words === undefined ? {} : { words }),
})

export const CANCEL_MESSAGE = "cancel"
export const KEY_READY = "ready"
export const KEY_NOT_NOW = "not_now"

export const neverAnswered = (view: AgentView): boolean => view.version.endsWith(".0")

export const waitsForKey = (
  view: AgentView,
): view is AgentView & { kind: "key"; key: KeyAsk } =>
  view.key !== undefined && view.state === "open" && neverAnswered(view)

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

export const isTextMessage = (view: AgentView): boolean =>
  view.actions?.some(({ sends }) => sends === true) === true

const chosenIn = (view: AgentView) =>
  view.actions?.find((action) => action.id === view.pressed)

export const wentOut = (view: AgentView): boolean =>
  view.state !== "open" && chosenIn(view)?.sends === true

export function endedDetail(view: AgentView, text: string): string {
  const chosen = chosenIn(view)
  if (chosen?.sends) return view.words ?? text
  if (!chosen) return view.words ?? text
  if (view.kind === "message" && chosen.id === CANCEL_MESSAGE) return "Not sent"
  return view.words === undefined
    ? `You chose ${chosen.label}`
    : `You chose ${chosen.label}: “${view.words}”`
}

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
      view.words === other.words &&
      sameClock(view.clock, other.clock)
    )
  })
}

const viewCalls: ReadonlySet<string> = new Set([
  "nessa-agents/show_view",
  "nessa-agents/set_timer",
  "nessa-agents/show_number",
  "nessa-agents/suggest_tools",
  "nessa-secrets/ask_for_secret",
])

export const isViewCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
  readonly status?: string
}): boolean =>
  tool.mcp !== undefined &&
  viewCalls.has(`${tool.mcp.server}/${tool.mcp.tool}`) &&
  tool.status !== "failed"

export const newestPage = (views: readonly AgentView[]): string | undefined =>
  views.filter(({ kind }) => kind === "page").at(-1)?.viewId

export type FigureView = AgentView & { figure: FigureFacts }
