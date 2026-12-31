export const MESSAGES_TAB_ID = "nessa:messages"

const KEPT_TAB = "nessa:kept:"

export const keptTabId = (artifactId: string) => `${KEPT_TAB}${artifactId}`

export const keptTabOf = (tabId: string) =>
  tabId.startsWith(KEPT_TAB) ? tabId.slice(KEPT_TAB.length) : undefined

export type MessagesTabState = "closed" | "open" | "viewing"

export function stripOrder(
  messages: MessagesTabState,
  conversations: readonly string[],
  keptPages: readonly string[],
  update: string | null,
): string[] {
  return [
    ...(messages === "closed" ? [] : [MESSAGES_TAB_ID]),
    ...conversations,
    ...keptPages.map(keptTabId),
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
  keptPage: boolean,
): "update" | "messages" | "kept-page" | "conversation" {
  if (updateViewing) return "update"
  if (messages === "viewing") return "messages"
  return keptPage ? "kept-page" : "conversation"
}

export function composerHidden(
  updateViewing: boolean,
  messages: MessagesTabState,
  keptPage: boolean,
): boolean {
  return updateViewing || messages === "viewing" || keptPage
}

export function dropShowsDraft(
  messages: MessagesTabState,
  keptPage: boolean,
  target: string,
  activeId: string,
): boolean {
  return (messages === "viewing" || keptPage) && target === activeId
}
