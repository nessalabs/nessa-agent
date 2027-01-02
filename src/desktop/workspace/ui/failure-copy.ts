import { FILE_NOT_KEPT } from "../model/kept-draft"
import { UNNAMED_PERSON } from "../../../conversation"
import {
  startupRefusalSentence,
  wrongStageSentence,
  type StageMismatch,
} from "../../../host/startup-refusals"
import type { Delivery } from "../model/transcript"
import type { WorkspaceFailureReason } from "../model/failure"
import { LOCAL_GATEWAY_ID } from "../model/gateway-id"

const copy: Record<WorkspaceFailureReason, string> = {
  unavailable: "Nessa couldn’t confirm this just now.",
  "unknown-session": "This chat is no longer there.",
  "not-waiting": "This was already answered.",
  "agent-not-configured": "This agent needs setup.",
  "agent-unavailable": "This agent isn’t offered here right now.",
  "not-supported": "This isn’t available for this chat.",
  "signed-out": "This window isn’t signed in to the local server.",
  "not-started": startupRefusalSentence("not-provisioned"),
  "not-ready": startupRefusalSentence("not-ready"),
  "still-starting": startupRefusalSentence("still-starting"),
  "not-listening": startupRefusalSentence("not-listening"),
  "wrong-stage": wrongStageSentence(null),
  "source-gone":
    "This chat’s recorded version is no longer at its source. Other chats are unchanged.",
  "source-changed":
    "This chat’s recorded version changed at its source, so it was not restored. Other chats are unchanged.",
}

export function failureCopy(
  reason: WorkspaceFailureReason,
  stages?: StageMismatch | null,
): string {
  if (reason === "wrong-stage") return wrongStageSentence(stages)
  return copy[reason]
}

export type ReadSubject = "index" | "conversation"

const readCopy: Record<ReadSubject, Record<WorkspaceFailureReason, string>> = {
  index: {
    ...copy,
    unavailable: "Nessa couldn’t read the local server’s chats just now.",
  },
  conversation: {
    ...copy,
    unavailable: "Nessa couldn’t read this chat just now.",
  },
}

export function readFailureCopy(
  reason: WorkspaceFailureReason,
  read: ReadSubject,
  stages?: StageMismatch | null,
): string {
  if (reason === "wrong-stage") return wrongStageSentence(stages)
  return readCopy[read][reason]
}

export const offersModelKeys = (
  code: string | undefined,
  gatewayId: string,
  teams: boolean,
): boolean => teams && code === "model_account_missing" && gatewayId === LOCAL_GATEWAY_ID

export function commentOnlyShareSentence(ownerName?: string): string {
  const trimmed = ownerName?.trim()
  const owner = trimmed && trimmed !== UNNAMED_PERSON ? trimmed : "the owner"
  return `You can comment on this chat but not send to it. Ask ${owner} for use access.`
}

export function resendable(delivery: Extract<Delivery, { state: "failed" }>): boolean {
  const code = delivery.diagnostic?.code
  return (
    !delivery.answerUnconfirmed &&
    delivery.reason !== "not-waiting" &&
    code !== "stale_permission" &&
    code !== "view_changed" &&
    code !== FILE_NOT_KEPT &&
    code !== "steering_unconfirmed" &&
    code !== "share_comment_only"
  )
}

export const messageTooLongCopy = "This message is too long to send. Shorten it."

export const answerUnconfirmed = "Answer unconfirmed"

export const waitingForTurn = "Waiting for this turn to finish"

export function unsentLabel(
  reason: WorkspaceFailureReason,
  code: string | undefined,
  setupFailed: boolean,
  message?: string,
  ownerName?: string,
): string {
  if (code === "share_comment_only") return commentOnlyShareSentence(ownerName)
  if (code === "agent_exited" && message) return message
  switch (code) {
    case "stale_permission":
      return "This question is no longer waiting"
    case "view_changed":
      return "That card changed first"
    case "selection_changed":
      return "The model changed in another window"
    case "model_refresh_failed":
      return "Model changed. Couldn’t refresh the chat."
    case "model_change_not_applied":
      return "Model didn’t change"
    case "model_change_uncertain":
      return "Model change unconfirmed"
    case "steering_unconfirmed":
      return "May not have reached the agent"
    case FILE_NOT_KEPT:
      return "A file was not kept. Dismiss to edit."
    case "send_unconfirmed":
      return "May not have been sent"
    case "agent_sign_in_required":
      return "Not signed in"
    case "not_a_repository":
      return "Not a Git repository"
    case "branch_not_found":
      return "Branch not found"
    case "own_copy_not_made":
      return "Worktree not made"
    case "earlier_try_in_the_way":
      return "Earlier try in the way"
    case "branches_unread":
      return "Couldn’t read the branches"
    case "own_worktree_not_offered":
      return "No worktrees here"
    case "environment_not_configured":
      return "Boat not connected"
    case "model_account_missing":
      return "No model key"
    case "model_not_offered_by_provider":
      return "Model not available"
  }
  if (setupFailed) return "Container didn’t start"
  switch (code) {
    case "environment_unavailable":
    case "environment_unreachable":
      return "Machine unreachable"
  }
  switch (reason) {
    case "agent-not-configured":
      return "Agent needs setup"
    case "agent-unavailable":
      return "Agent not offered"
    case "signed-out":
      return "Not signed in"
    default:
      return "Couldn’t send"
  }
}
