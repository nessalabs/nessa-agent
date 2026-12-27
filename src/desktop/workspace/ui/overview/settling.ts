import type { Approval, ApprovalChoice, ApprovalOption } from "../../model/transcript"
import type { SessionSummary } from "../../model/workspace-index"

export interface Settling {
  readonly sessionId: string
  readonly summary: SessionSummary
  readonly approval: Approval
  readonly choice: ApprovalChoice
  readonly phase: "answering" | "leaving"
}

export const answeredLabels: Readonly<Record<ApprovalChoice, string>> = {
  once: "Allowed",
  always: "Always allowed",
  deny: "Denied",
}

export type OnAnswer = (
  summary: SessionSummary,
  approval: Approval,
  option: ApprovalOption,
  at: number,
) => void
