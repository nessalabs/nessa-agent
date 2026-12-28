import { notify, type JsonObject, type Outgoing } from "./json-rpc"

export type CallPhase =
  | { readonly kind: "streaming"; readonly partial: JsonObject }
  | { readonly kind: "running"; readonly arguments?: JsonObject }
  | { readonly kind: "done"; readonly arguments: JsonObject; readonly result: JsonObject }
  | {
      readonly kind: "cancelled"
      readonly arguments?: JsonObject
      readonly reason?: string
    }

export interface AppCall {
  readonly sessionId: string
  readonly executionId: string
  readonly toolId: string
  readonly tool: string
  readonly definition?: JsonObject
  readonly resourceUri: string
  readonly phase: CallPhase
}

export function callView(call: AppCall): string {
  return JSON.stringify([call.sessionId, call.executionId, call.toolId, call.resourceUri])
}

export interface CallTold {
  readonly partial?: string
  readonly input: boolean
  readonly end: boolean
}

export const nothingTold: CallTold = { input: false, end: false }

function completeArguments(phase: CallPhase): JsonObject | undefined {
  return phase.kind === "streaming" ? undefined : phase.arguments
}

export function toolNotifications(
  told: CallTold,
  phase: CallPhase,
): { readonly send: readonly Outgoing[]; readonly told: CallTold } {
  const send: Outgoing[] = []
  let next = told
  if (next.end) return { send, told: next }
  if (!next.input && phase.kind === "streaming") {
    const text = JSON.stringify(phase.partial)
    if (text !== next.partial) {
      send.push(
        notify("ui/notifications/tool-input-partial", { arguments: phase.partial }),
      )
      next = { ...next, partial: text }
    }
  }
  const args = completeArguments(phase)
  if (!next.input && args) {
    send.push(notify("ui/notifications/tool-input", { arguments: args }))
    next = { ...next, input: true }
  }
  if (phase.kind === "done") {
    send.push(notify("ui/notifications/tool-result", phase.result))
    next = { ...next, end: true }
  }
  if (phase.kind === "cancelled") {
    send.push(
      notify(
        "ui/notifications/tool-cancelled",
        phase.reason === undefined ? {} : { reason: phase.reason },
      ),
    )
    next = { ...next, end: true }
  }
  return { send, told: next }
}
