export const MESSAGES_TAB_ID = "nessa:messages"

export type MessagesTabState = "closed" | "open" | "viewing"

export function stripOrder(
  messages: MessagesTabState,
  conversations: readonly string[],
  update: string | null,
): string[] {
  return [
    ...(messages === "closed" ? [] : [MESSAGES_TAB_ID]),
    ...conversations,
    ...(update === null ? [] : [update]),
  ]
}

export function messagesAfter(
  messages: MessagesTabState,
  event: "show" | "leave" | "close",
): MessagesTabState {
  switch (event) {
    case "show":
      return "viewing"
    case "leave":
      return messages === "viewing" ? "open" : messages
    case "close":
      return "closed"
  }
}

export function tabClosed(
  updateViewing: boolean,
  messages: MessagesTabState,
): "update" | "messages" | "conversation" {
  if (updateViewing) return "update"
  if (messages === "viewing") return "messages"
  return "conversation"
}

export function composerHidden(
  updateViewing: boolean,
  messages: MessagesTabState,
): boolean {
  return updateViewing || messages === "viewing"
}

export function dropShowsDraft(
  messages: MessagesTabState,
  target: string,
  activeId: string,
): boolean {
  return messages === "viewing" && target === activeId
}
