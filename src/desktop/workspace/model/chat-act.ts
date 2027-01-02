import type { WorkspaceFailureReason } from "./failure"

export type ChatAct =
  "stop" | "pin" | "archive" | "rename" | "fork" | "side-chat" | "delete"

export type ChatActFailure = {
  readonly act: ChatAct
  readonly sessionId: string
  readonly title: string
  readonly outcome: "refused" | "unknown"
  readonly reason: WorkspaceFailureReason
}

export interface ChatActNote {
  readonly key: string
  readonly title: string
  readonly body: string
}

const words: Record<ChatAct, { readonly refused: string; readonly unknown: string }> = {
  stop: {
    refused: "Couldn’t stop the agent",
    unknown: "The agent may still be working",
  },
  pin: {
    refused: "Couldn’t change the pin",
    unknown: "The pin may not have changed",
  },
  archive: {
    refused: "Couldn’t archive the chat",
    unknown: "The chat may not have been archived",
  },
  rename: {
    refused: "Couldn’t rename the chat",
    unknown: "The chat may not have been renamed",
  },
  fork: {
    refused: "Couldn’t fork the chat",
    unknown: "The chat may not have been forked",
  },
  "side-chat": {
    refused: "Couldn’t start a side chat",
    unknown: "The side chat may not have started",
  },
  delete: {
    refused: "Couldn’t delete the chat",
    unknown: "The chat may not have been deleted",
  },
}

const LONGEST_NAME = 60

function nameOf(title: string): string {
  const letters = [...title.trim()]
  if (letters.length === 0) return "New chat"
  return letters.length > LONGEST_NAME
    ? `${letters.slice(0, LONGEST_NAME).join("").trimEnd()}…`
    : letters.join("")
}

function becauseOf({ outcome, reason }: ChatActFailure): string {
  if (outcome === "unknown") return "Nessa got no answer. Check before you try again."
  switch (reason) {
    case "unknown-session":
      return "It isn’t there any more."
    case "signed-out":
      return "Sign in first, then try again."
    case "not-supported":
      return "That isn’t possible in this chat."
    default:
      return "It can’t be done right now. Try again in a moment."
  }
}

export const chatActKey = (act: ChatAct, sessionId: string) =>
  `chat-act:${act}:${sessionId}`

export function chatActNote(failure: ChatActFailure): ChatActNote {
  return {
    key: chatActKey(failure.act, failure.sessionId),
    title: words[failure.act][failure.outcome],
    body: `${nameOf(failure.title)}. ${becauseOf(failure)}`,
  }
}
