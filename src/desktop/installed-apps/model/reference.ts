export interface ChatReference {
  readonly kind: "chat"
  readonly conversationId: string
}

export type Reference = ChatReference

export type OpenRefusal = "invalid_request" | "not_found" | "unavailable"

export type Opened =
  | { readonly kind: "open"; readonly reference: Reference }
  | { readonly kind: "refused"; readonly code: OpenRefusal }

export interface AppReach {
  readonly projectId: string | undefined
  readonly unread: (conversationId: string) => boolean
  readonly projectOf: (conversationId: string) => string | undefined
}

function readReference(value: unknown): Reference | undefined {
  if (value === null || typeof value !== "object") return undefined
  const { kind, conversationId } = value as Partial<Record<string, unknown>>
  return kind === "chat" &&
    typeof conversationId === "string" &&
    conversationId.length > 0
    ? { kind, conversationId }
    : undefined
}

export function openedByApp(asked: unknown, reach: AppReach): Opened {
  const reference = readReference(asked)
  if (reference === undefined) return { kind: "refused", code: "invalid_request" }
  if (reach.unread(reference.conversationId))
    return { kind: "refused", code: "unavailable" }
  const { projectId } = reach
  return projectId !== undefined &&
    reach.projectOf(reference.conversationId) === projectId
    ? { kind: "open", reference }
    : { kind: "refused", code: "not_found" }
}
