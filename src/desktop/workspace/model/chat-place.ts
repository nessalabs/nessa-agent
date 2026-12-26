import { parseQualifiedId, qualifyEntityId, type QualifiedEntityId } from "./gateway-id"
import type { SessionSummary } from "./workspace-index"

export type ChatWork = "here" | "going" | "there" | "returning"

export interface FolderAsk {
  readonly askId: string
  readonly path: string
  readonly why: string
}

export interface ChatPlace {
  readonly sessionId: string
  readonly work: ChatWork
  readonly boxId: string | null
  readonly trouble: string | null
  readonly told: string | null
  readonly folderAsk?: FolderAsk | null
}

export function isMoving({ work }: Pick<ChatPlace, "work">): boolean {
  return work === "going" || work === "returning"
}

export interface ChatRoutes {
  readonly placed: ReadonlySet<string>
  readonly away: ReadonlyMap<string, string>
  readonly boxes: ReadonlySet<string>
}

export function chatRoutes(
  places: readonly ChatPlace[],
  boxGateways: ReadonlyMap<string, string>,
): ChatRoutes {
  const away = new Map<string, string>()
  for (const { sessionId, work, boxId } of places) {
    if (boxId === null || (work !== "there" && work !== "returning")) continue
    const gatewayId = boxGateways.get(boxId)
    if (gatewayId !== undefined) away.set(sessionId, gatewayId)
  }
  return {
    placed: new Set(places.map((place) => place.sessionId)),
    away,
    boxes: new Set(boxGateways.values()),
  }
}

export function askedStatus(
  session: SessionSummary,
  place: Pick<ChatPlace, "folderAsk"> | undefined,
): SessionSummary {
  const { statusWithoutAsk, ...rest } = session
  const own =
    session.status === "needs-you" ? (statusWithoutAsk ?? session.status) : session.status
  if (place?.folderAsk)
    return session.status === "needs-you" && statusWithoutAsk !== undefined
      ? session
      : { ...rest, status: "needs-you", statusWithoutAsk: own }
  return statusWithoutAsk === undefined ? session : { ...rest, status: own }
}

export function runsOn(routes: ChatRoutes, sessionId: string): QualifiedEntityId {
  const gatewayId = routes.away.get(sessionId)
  return gatewayId === undefined
    ? parseQualifiedId(sessionId)
    : { gatewayId, rawId: sessionId }
}

export interface MovedChats {
  readonly boxes: Pick<ReadonlySet<string>, "has">
  readonly placed: Pick<ReadonlySet<string>, "has">
}

export function knownAs(routes: MovedChats, gatewayId: string, rawId: string): string {
  return routes.boxes.has(gatewayId) && routes.placed.has(rawId)
    ? rawId
    : qualifyEntityId(gatewayId, rawId)
}

export interface ChatIds {
  runsOn(sessionId: string): QualifiedEntityId
  knownAs(gatewayId: string, rawId: string): string
  onMoved(listener: () => void): () => void
}

export function chatIds(routes: () => ChatRoutes, onMoved: ChatIds["onMoved"]): ChatIds {
  return {
    runsOn: (sessionId) => runsOn(routes(), sessionId),
    knownAs: (gatewayId, rawId) => knownAs(routes(), gatewayId, rawId),
    onMoved,
  }
}

export const chatsStay: ChatIds = chatIds(
  () => chatRoutes([], new Map()),
  () => () => {},
)

export function placeOfChat(
  places: Readonly<Record<string, ChatPlace>>,
  sessionId: string,
): ChatPlace | undefined {
  return Object.hasOwn(places, sessionId) ? places[sessionId] : undefined
}
