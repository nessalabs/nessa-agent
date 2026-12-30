import type { CommandFailure } from "../../model"
import type { ControlOutcome } from "../ports"

export function controlFailureMessage(
  reason: CommandFailure | undefined,
  outcome: ControlOutcome,
): string | undefined {
  if (reason === "attachment-cleanup-unavailable")
    return "The conversation stopped, but the gateway could not release the images it had stored for it. Nothing here depends on them; what the gateway still holds is its own to account for."
  if (deletedAnyway(reason)) return deletedMessage(reason, "The conversation")
  switch (outcome) {
    case "unknown":
    case "settled":
      return undefined
    case "applied":
      return "The gateway recorded your choice before the request failed, so there is nothing to answer again. The conversation has been read again to show where it stands."
    case "refused":
      return nothingWasDone(reason)
  }
}

export type DeletedAnyway = "conversation-erasure-incomplete" | "deletion-unrecorded"

export function deletedAnyway(
  reason: CommandFailure | undefined,
): reason is DeletedAnyway {
  return reason === "conversation-erasure-incomplete" || reason === "deletion-unrecorded"
}

export function deletedMessage(reason: DeletedAnyway, subject: string): string {
  const left =
    reason === "conversation-erasure-incomplete"
      ? "What the gateway stored for it is not all removed yet"
      : "The gateway could not finish recording the deletion yet"
  return `${subject} was deleted. ${left}; the gateway tries again when it next starts.`
}

function nothingWasDone(
  reason:
    | Exclude<
        CommandFailure,
        | "attachment-cleanup-unavailable"
        | "conversation-erasure-incomplete"
        | "deletion-unrecorded"
      >
    | undefined,
): string {
  switch (reason) {
    case "agent-startup-deadline":
      return "The agent was still starting and ran out of time, so nothing was done. Starting it is slowest the first time after an install or update; once the runtime is warm this normally works."
    case "agent-exited":
      return "The agent stopped before it started, so nothing was done."
    case "agent-sign-in-required":
      return "The agent is not signed in on the computer this conversation runs on, so nothing was done. Sign it in there, then try again."
    case "agent-not-configured":
      return 'This gateway is not set up for the agent this conversation runs on, so nothing was done. Any other agent here is unaffected. Add a runtime for it under "agents.runtimes" and restart the gateway.'
    case "agent-unsupported":
      return "This conversation runs on an agent this version of Nessa cannot open, so nothing was done."
    case "context-not-restored":
      return "The agent could not reopen this chat's saved session, so nothing was done. Start fresh to go on in a new session that is given the earlier turns."
    case "agent-unavailable":
      return "This conversation's agent is not offered on this gateway right now: it is not enabled here, its launch changed since it was enabled, the catalog stopped listing it, or its program is not installed. Nothing was done."
    case "conversations-not-configured":
      return "This gateway is not set up to run conversations, so nothing was done. Configure an agent and restart it."
    case "sandbox-unavailable":
      return "The gateway could not give this conversation's agent the sandbox it runs in, so the agent did not start and nothing was done."
    case "environment-not-configured":
      return "An older version of Nessa ran this conversation on another computer, and each computer now runs only its own agents, so nothing was done. Its history stays readable; start a new conversation to carry on."
    case "environment-unavailable":
      return "The computer this conversation ran on could not run its agent, so nothing was done."
    case "conversation-not-found":
      return "The gateway no longer has this conversation, so nothing was done."
    case "conversation-state-unreadable":
      return "Nessa cannot read this conversation's saved state, so nothing was done. Start a new conversation to carry on."
    case "source-gone":
      return "This conversation's recorded version is no longer at its source, so nothing was done. Other conversations are unchanged."
    case "source-changed":
      return "This conversation's recorded version changed at its source, so nothing was done. Other conversations are unchanged."
    case "conversation-deleted":
      return "This conversation was deleted, so nothing was done."
    case "channel-not-found":
      return "The gateway has no such channel, so nothing was done."
    case "conversation-capacity":
      return "The gateway has too many conversations open, so nothing was done. Close one and try again shortly."
    case "app-limit-reached":
      return "This app already has as many conversations as it may keep or run, so nothing was done. Stop the app in Settings › Plugins or delete some of its conversations, then try again."
    case "selection-changed":
      return "The model changed in another window. Nothing was changed here."
    case "model-unavailable":
      return "This gateway cannot run this conversation's selected model, so nothing was done."
    case "model-not-offered":
      return "The agent's account does not offer this conversation's selected model, so nothing was done."
    case "approval-mode-unavailable":
      return "This model does not offer that approval preset, so nothing was changed."
    case "approval-mode-not-applied":
      return "The provider did not confirm the requested approval preset. Read the conversation before trying again."
    case "approval-mode-uncertain":
      return "Nessa could not confirm the provider's approval preset. This conversation is blocked until recovery finishes."
    case "approval-request-conflict":
      return "That request ID already names a different change. Use a new request ID."
    case "turn-running":
      return "Wait for this conversation's current work to finish before changing approval."
    case "not-connected":
      return "Nessa is not connected to the gateway, so nothing was done."
    case "share-comment-only":
      return "You can comment on this chat, not control its agent, so nothing was done."
    case "question-changed":
    case "view-changed":
    case "image-input-unsupported":
    case "attachment-not-found":
    case "attachment-unavailable":
    case "invalid-request":
    case undefined:
      return "The gateway would not take this action, so nothing was done."
  }
}
