import type { CommandFailure } from "../../model"
import type { ControlOutcome } from "../ports"

/**
 * What to tell somebody whose conversation control the gateway could not run.
 *
 * The client has no sentence of its own for a control. Every one of them gets
 * the same constant — "Conversation control did not return a trustworthy
 * acknowledgement" — which names neither the command nor its cause, and claims
 * the outcome is unknown. So the outcome is what decides whether the panel
 * speaks: the constant stands where it is true, and where the gateway said
 * otherwise this contradicts it rather than repeating it.
 *
 * The reason only shapes the sentence; it never licenses one. A review the
 * gateway reports as still pending is certainly not applied under any code,
 * including one this build has no word for, and that case gets the same plain
 * "nothing was done" as the rest. Saying so is not reading an unknown code as a
 * known one: what happened came from the gateway's own verdict, and the reason
 * stays untyped.
 *
 * A refused *message* is the other half of this vocabulary and says its own
 * sentences in `send-draft.ts`. Same reasons, different news: a control has no
 * draft to hand back.
 */
export function controlFailureMessage(
  reason: CommandFailure | undefined,
  outcome: ControlOutcome,
): string | undefined {
  // The one code whose news is the code itself, whatever became of the rest of
  // the command: the protocol defines it as a close that did happen whose
  // release of this conversation's uploads did not, and the gateway raises it
  // from nowhere else. Nothing in this panel depends on those files — a draft's
  // stored images are forgotten after any close, acknowledged or not — so this
  // reports rather than asks.
  if (reason === "attachment-cleanup-unavailable")
    return "The conversation stopped, but the gateway could not release the images it had stored for it. Nothing here depends on them; what the gateway still holds is its own to account for."
  // The other codes that are news rather than a refusal: the delete happened.
  if (deletedAnyway(reason)) return deletedMessage(reason, "The conversation")
  switch (outcome) {
    // Exactly what the client's constant says, so there is nothing to add.
    case "unknown":
      return undefined
    // Only a permission answer can reach this: the gateway reported the
    // reviewed option as consumed, which it calls authoritative. The choice
    // took effect and the command failed after it, so asking for it again
    // would be asking somebody to decide something already decided.
    case "applied":
      return "The gateway recorded your choice before the request failed, so there is nothing to answer again. The conversation has been read again to show where it stands."
    case "refused":
      return nothingWasDone(reason)
  }
}

/** The failures a delete answers only once the conversation is deleted. */
export type DeletedAnyway = "conversation-erasure-incomplete" | "deletion-unrecorded"

/** Whether a failed delete is one that happened: the one owner of that rule. */
export function deletedAnyway(
  reason: CommandFailure | undefined,
): reason is DeletedAnyway {
  return reason === "conversation-erasure-incomplete" || reason === "deletion-unrecorded"
}

/**
 * A delete that happened with something left to finish, said of `subject`: the
 * one sentence for both news codes, whoever names the conversation.
 */
export function deletedMessage(reason: DeletedAnyway, subject: string): string {
  const left =
    reason === "conversation-erasure-incomplete"
      ? "What the gateway stored for it is not all removed yet"
      : "The gateway could not finish recording the deletion yet"
  return `${subject} was deleted. ${left}; the gateway tries again when it next starts.`
}

/**
 * The gateway decided this control without applying any of it. Said plainly,
 * with whatever the reason adds — and said anyway when it adds nothing, because
 * "nothing was done" is the part that matters and it does not come from the
 * code. Total over the vocabulary, so a reason added to it has to be answered
 * here rather than quietly collapsing into the general case.
 */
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
    // This conversation's agent specifically, and not the gateway's agents in
    // general: a gateway that runs none at all answers
    // `conversations-not-configured` below, and this code is raised only for an
    // agent a conversation named that `agents.runtimes` does not. Saying the
    // gateway has no agent configured is the exact confusion the server split
    // these two codes to prevent — it tells somebody with a working Claude, who
    // pressed Close on a Codex tab, to go and configure an agent they already
    // have.
    case "agent-not-configured":
      return 'This gateway is not set up for the agent this conversation runs on, so nothing was done. Any other agent here is unaffected. Add a runtime for it under "agents.runtimes" and restart the gateway.'
    // No remedy offered, because none of the ones a panel could name is true.
    // The agents this build can drive are compiled in, so no edit to
    // `config.json` adds one — and naming an agent there that has no adapter
    // stops the gateway starting at all, which turns one stranded conversation
    // into no gateway. The real repair belongs to whoever runs the server: a
    // build that knows the agent the conversation was written with. Same
    // news as the client's own sentence for this code, so the panel
    // says the same thing whether you typed or clicked.
    case "agent-unsupported":
      return "This conversation runs on an agent this version of Nessa cannot open, so nothing was done."
    case "context-not-restored":
      return "The agent could not reopen this chat's saved session, so nothing was done. Start fresh to go on in a new session that is given the earlier turns."
    case "agent-unavailable":
      return "This conversation's agent is not offered on this gateway right now: it is not enabled here, its launch changed since it was enabled, the catalog stopped listing it, or its program is not installed. Nothing was done."
    // The gateway-wide fact, and the only arm here that is about the gateway
    // having no agent rather than about this conversation's.
    case "conversations-not-configured":
      return "This gateway is not set up to run conversations, so nothing was done. Configure an agent and restart it."
    case "sandbox-unavailable":
      return "The gateway could not give this conversation's agent the sandbox it runs in, so the agent did not start and nothing was done."
    // An older build placed this conversation on another computer. Every
    // gateway now runs only its own agents (ADR 1417), so it cannot run.
    case "environment-not-configured":
      return "An older version of Nessa ran this conversation on another computer, and each computer now runs only its own agents, so nothing was done. Its history stays readable; start a new conversation to carry on."
    // Answered only by builds that still ran agents on other computers.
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
      return "That request ID already names a different approval change. Use a new request ID."
    case "turn-running":
      return "Wait for this conversation's current work to finish before changing approval."
    case "not-connected":
      return "Nessa is not connected to the gateway, so nothing was done."
    case "share-comment-only":
      return "You can comment on this chat, not control its agent, so nothing was done."
    // Nothing these add is worth a sentence to somebody who pressed a control:
    // the image codes describe a message, `invalid-request` says only what the
    // sentence already says, and an undefined reason is a code with no word
    // here at all. What they share is the part that matters.
    case "image-input-unsupported":
    case "attachment-not-found":
    case "attachment-unavailable":
    case "invalid-request":
    case undefined:
      return "The gateway would not take this action, so nothing was done."
  }
}
