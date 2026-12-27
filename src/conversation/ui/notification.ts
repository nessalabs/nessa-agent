import type { Conversation, ReadFailure, UserTurn } from "../model"

export type ConversationNotice = {
  title: string
  description: string
  retry:
    | { kind: "submission"; executionId: string }
    | { kind: "refresh" }
    | { kind: "draft"; turnId: string }
    | null
}

function readNotice(reason: ReadFailure): ConversationNotice {
  switch (reason) {
    case "configuration-changed":
      return {
        title: "Conversation setup changed",
        description: "This chat uses an older setup. Start a new chat.",
        retry: null,
      }
    case "state-unreadable":
      return {
        title: "Conversation cannot be read",
        description: "This chat can't be opened. Start a new chat.",
        retry: null,
      }
    case "deleted":
      return {
        title: "Conversation deleted",
        description: "This chat was deleted. Your draft is still here to copy.",
        retry: null,
      }
    case "source-gone":
      return {
        title: "Recorded version unavailable",
        description: "This chat’s version is gone from its source.",
        retry: { kind: "refresh" },
      }
    case "source-changed":
      return {
        title: "Recorded version changed",
        description: "This chat’s version changed at its source, so it wasn’t restored.",
        retry: null,
      }
    case "unavailable":
      return {
        title: "Conversation not refreshed",
        description: "This chat may be out of date. Retrying.",
        retry: { kind: "refresh" },
      }
  }
}

function outranksACommand(reason: ReadFailure): boolean {
  switch (reason) {
    case "configuration-changed":
    case "state-unreadable":
    case "deleted":
    case "source-gone":
    case "source-changed":
      return true
    case "unavailable":
      return false
  }
}

export function conversationNotice(
  conversation: Conversation,
): ConversationNotice | null {
  if (conversation.readError && outranksACommand(conversation.readError))
    return readNotice(conversation.readError)
  const unknown = conversation.turns.find(
    (turn) => turn.from === "user" && turn.receipt === "unknown" && turn.turnId,
  )
  if (unknown?.from === "user" && unknown.turnId)
    return {
      title: "Delivery unknown",
      description:
        "Your message may have arrived. Retry checks without sending it again.",
      retry: { kind: "submission", executionId: unknown.turnId },
    }
  const failed = [...conversation.turns]
    .reverse()
    .filter((turn): turn is UserTurn => turn.from === "user" && turn.receipt === "failed")
  const current = failed.find((turn) => turn.id === conversation.errorTurn)
  if (current) return unsentNotice(current)
  const error = conversation.remote?.interactionViewError ?? conversation.error
  const startupFailure = conversation.remote?.lifecycle.failure
  if (startupFailure)
    return {
      title: "Agent could not start",
      description: startupFailure.message,
      retry: { kind: "refresh" },
    }
  const evidenceFailure = conversation.remote?.lifecycle.evidenceFailure
  if (evidenceFailure)
    return {
      title: "Agent lifecycle record failed",
      description: evidenceFailure.message,
      retry: { kind: "refresh" },
    }
  if (error)
    return {
      title:
        conversation.failure === "agent-startup-deadline"
          ? "Agent was still starting"
          : "Conversation needs attention",
      description: error,
      retry: { kind: "refresh" },
    }
  if (failed[0]) return unsentNotice(failed[0])
  return conversation.readError ? readNotice(conversation.readError) : null
}

function unsentNotice(turn: UserTurn): ConversationNotice {
  return {
    title: "Error sending",
    description: turn.error ?? "The message could not be sent.",
    retry: { kind: "draft", turnId: turn.id },
  }
}
