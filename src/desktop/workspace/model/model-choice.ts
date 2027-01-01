import { agentForProvider } from "../../model/composer-options"
import type { ModelRef } from "./workspace-index"
import type { WorkspaceFailureReason } from "./failure"
import type { ModelEffect, ModelRequest, ModelSelection } from "../../../chat-core"

export function usableSelection(
  agent: string | undefined,
  model: ModelRef | undefined,
): boolean {
  return !!agent && !!model?.modelId.trim() && agentForProvider(model.provider) === agent
}

interface ModelTarget {
  readonly messageId: string
  readonly model: ModelRef
  readonly selection: ModelSelection
}

interface AskedChoice extends ModelTarget, ModelRequest {}

interface ModelFailure extends AskedChoice {
  readonly state: "refused" | "unknown"
  readonly reason: WorkspaceFailureReason
  readonly code?: string
}

export type ModelChoice =
  | (AskedChoice & { readonly state: "asking" })
  | (AskedChoice & { readonly state: "refresh-required" })
  | (AskedChoice & { readonly state: "refreshing" })
  | ModelFailure
  | (ModelTarget & { readonly state: "superseded" })

export type ModelSettlement =
  | (AskedChoice & { readonly state: "confirmed" })
  | (AskedChoice & { readonly state: "refresh-required" })
  | ModelFailure

export interface ModelControl {
  readonly pending?: {
    readonly requestId: string
    readonly requestedModel: string
    readonly status: "changing" | "recovery_required"
  }
  readonly effect?: ModelEffect
}
