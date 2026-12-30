export type ChatCardPlace = "side" | "pointer" | "under" | "text"

export function chatCard(sessionId: string, place: ChatCardPlace) {
  return { "data-chat-card": sessionId, "data-chat-card-place": place } as const
}
