export type ShowRefusal = "invalid_request" | "not_found" | "unavailable"

export type Shown =
  | { readonly kind: "show"; readonly conversationId: string }
  | { readonly kind: "refused"; readonly code: ShowRefusal }

export type ChatListing = "listed" | "unlisted" | "unread"

function chatOf(value: unknown): string | undefined {
  if (value === null || typeof value !== "object") return undefined
  const { kind, conversationId } = value as Partial<Record<string, unknown>>
  return kind === "chat" &&
    typeof conversationId === "string" &&
    conversationId.length > 0
    ? conversationId
    : undefined
}

export function shownFor(
  reference: unknown,
  listing: (conversationId: string) => ChatListing,
): Shown {
  const conversationId = chatOf(reference)
  if (conversationId === undefined) return { kind: "refused", code: "invalid_request" }
  switch (listing(conversationId)) {
    case "listed":
      return { kind: "show", conversationId }
    case "unread":
      return { kind: "refused", code: "unavailable" }
    case "unlisted":
      return { kind: "refused", code: "not_found" }
  }
}
