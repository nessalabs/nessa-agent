export type AgentViewAction = { id: string; label: string; answer: string }

export type MessageDraft = { to: string; subject?: string; text: string }

export type KeyAsk = { name: string; service: string; why: string }

export type AgentView = {
  viewId: string
  version: string
  state: "open" | "answered" | "ended"
  pressed?: string
  kind: "message" | "key"
  message?: MessageDraft
  key?: KeyAsk
  actions?: AgentViewAction[]
  fallback: string
}

export type ViewPress = { viewId: string; version: string; action: string }

export const pressOn = (view: AgentView, action: string): ViewPress => ({
  viewId: view.viewId,
  version: view.version,
  action,
})

export const KEY_READY = "ready"
export const KEY_NOT_NOW = "not_now"

export const waitsForKey = (
  view: AgentView,
): view is AgentView & { kind: "key"; key: KeyAsk } =>
  view.key !== undefined && view.state === "open" && view.version.endsWith(".0")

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
      view.pressed === other.pressed
    )
  })
}

const viewCalls: ReadonlySet<string> = new Set([
  "nessa-agents/show_view",
  "nessa-secrets/ask_for_secret",
])

export const isViewCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
  readonly status?: string
}): boolean =>
  tool.mcp !== undefined &&
  viewCalls.has(`${tool.mcp.server}/${tool.mcp.tool}`) &&
  tool.status !== "failed"
