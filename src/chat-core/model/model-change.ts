export interface ModelSelection {
  readonly agent: string
  readonly modelId: string
}

export interface ModelAttempt {
  readonly requestId: string
  readonly method: "setModel" | "switchAgent"
}

export type ModelEffect = "subsequentResponses" | "nextTurn"

export interface ModelReceipt {
  readonly requestId: string
  readonly model: string
  readonly approvalMode: "ask" | "auto" | "full"
  readonly effect: ModelEffect
}

export interface ModelRequest {
  readonly selection: ModelSelection
  readonly attempt: ModelAttempt
}

export type ModelIntent = "pick" | "retry" | "guard"

export function sameSelection(a: ModelSelection, b: ModelSelection): boolean {
  return a.agent === b.agent && a.modelId === b.modelId
}

export interface ModelNeeds {
  readonly wanted: ModelSelection
  readonly intent: ModelIntent | undefined
  readonly attempt: ModelAttempt | undefined
  readonly current: ModelSelection | undefined
  readonly unread: boolean
  readonly unknown: ModelRequest | undefined
  readonly changing: boolean
}

export function mayChangeModel({
  wanted,
  attempt,
  current,
  unknown,
}: Pick<ModelNeeds, "wanted" | "attempt" | "current" | "unknown">): boolean {
  return !!attempt || !!unknown || !current || !sameSelection(current, wanted)
}

export type ModelPlan =
  | { readonly step: "send"; readonly settlesPick: boolean }
  | { readonly step: "ask"; readonly attempt: ModelAttempt }
  | {
      readonly step: "stop"
      readonly why: "unread" | "changing" | "selection-changed"
    }

export function planModelChange(
  needs: ModelNeeds,
  newRequestId: () => string,
): ModelPlan {
  const { wanted, intent, attempt, current, unread, unknown, changing } = needs
  if (unread) return { step: "stop", why: "unread" }
  if (intent !== "pick" && intent !== "retry") {
    if (!current) return { step: "stop", why: "unread" }
    return sameSelection(current, wanted)
      ? { step: "send", settlesPick: false }
      : { step: "stop", why: "selection-changed" }
  }
  if (!mayChangeModel(needs)) return { step: "send", settlesPick: true }
  if (changing) return { step: "stop", why: "changing" }
  if (attempt) return { step: "ask", attempt }
  if (unknown && sameSelection(unknown.selection, wanted))
    return { step: "ask", attempt: unknown.attempt }
  return {
    step: "ask",
    attempt: {
      requestId: newRequestId(),
      method: current?.agent === wanted.agent ? "setModel" : "switchAgent",
    },
  }
}
