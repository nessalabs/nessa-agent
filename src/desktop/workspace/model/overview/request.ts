import type { WorkspaceFailureReason } from "../failure"
import type { Approval, Transcript } from "../transcript"

export type Request =
  | { readonly kind: "reading" }
  | { readonly kind: "approval"; readonly approval: Approval }
  | { readonly kind: "question" }
  | { readonly kind: "unreadable"; readonly reason: WorkspaceFailureReason }

export function requestOf(
  conversation: Pick<Transcript, "approvals"> | undefined,
  failure: WorkspaceFailureReason | undefined,
): Request {
  if (!conversation)
    return failure ? { kind: "unreadable", reason: failure } : { kind: "reading" }
  const approval = conversation.approvals[0]
  return approval ? { kind: "approval", approval } : { kind: "question" }
}
