import { agentForProvider } from "../../model/composer-options"
import type { ModelRef } from "./workspace-index"
import type { WorkspaceFailureReason } from "./failure"

export interface ModelSelection {
  readonly agent: string
  readonly modelId: string
}

export interface ModelAttempt {
  readonly requestId: string
  readonly method: "setModel" | "switchAgent"
}

export function usableSelection(
  agent: string | undefined,
  model: ModelRef | undefined,
): boolean {
  return !!agent && !!model?.modelId.trim() && agentForProvider(model.provider) === agent
}

export function sameSelection(a: ModelSelection, b: ModelSelection): boolean {
  return a.agent === b.agent && a.modelId === b.modelId
}

export type ModelEffect = "subsequentResponses" | "nextTurn"
export interface ModelReceipt {
  readonly requestId: string
  readonly model: string
  readonly approvalMode: "ask" | "auto" | "full"
  readonly effect: ModelEffect
}
interface ModelTarget {
  readonly messageId: string
  readonly model: ModelRef
  readonly selection: ModelSelection
}

interface ModelRequest extends ModelTarget {
  readonly attempt: ModelAttempt
}

interface ModelFailure extends ModelRequest {
  readonly state: "refused" | "unknown"
  readonly reason: WorkspaceFailureReason
  readonly code?: string
}

export type ModelChoice =
  | (ModelRequest & { readonly state: "asking" })
  | (ModelRequest & { readonly state: "refresh-required" })
  | (ModelRequest & { readonly state: "refreshing" })
  | ModelFailure
  | (ModelTarget & { readonly state: "superseded" })

export type ModelSettlement =
  | (ModelRequest & { readonly state: "confirmed" })
  | (ModelRequest & { readonly state: "refresh-required" })
  | ModelFailure

export interface ModelControl {
  readonly pending?: {
    readonly requestId: string
    readonly requestedModel: string
    readonly status: "changing" | "recovery_required"
  }
  readonly effect?: ModelEffect
}
