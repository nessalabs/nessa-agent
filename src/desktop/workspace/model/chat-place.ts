import { parseQualifiedId, qualifyEntityId } from "./gateway-id"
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

export function listedAs(
  { sessionId, work, boxId }: ChatPlace,
  boxGateways: ReadonlyMap<string, string>,
): string {
  const gatewayId =
    boxId !== null && (work === "there" || work === "returning")
      ? boxGateways.get(boxId)
      : undefined
  return gatewayId === undefined ? sessionId : qualifyEntityId(gatewayId, sessionId)
}

export function listedNow(listed: Readonly<Record<string, string>>, id: string): string {
  const { rawId } = parseQualifiedId(id)
  return Object.hasOwn(listed, rawId) ? listed[rawId] : id
}

export function listedPlaces(
  places: readonly ChatPlace[],
  boxGateways: ReadonlyMap<string, string>,
): Readonly<Record<string, string>> {
  return Object.fromEntries(
    places.map((place) => [place.sessionId, listedAs(place, boxGateways)]),
  )
}

export function inItsProject(
  id: string,
  home: SessionSummary,
  there: SessionSummary | undefined,
): SessionSummary {
  return {
    ...(there ?? home),
    id,
    gatewayId: parseQualifiedId(id).gatewayId,
    channelId: home.channelId,
    title: home.title,
    pinned: home.pinned,
    startedAt: home.startedAt,
    revision: home.revision + (there?.revision ?? 0),
  }
}

export interface JoinedChats {
  readonly sessions: readonly SessionSummary[]
  readonly listed: Readonly<Record<string, string>>
}

export function joinChats(
  sessions: readonly SessionSummary[],
  places: readonly ChatPlace[],
  boxGateways: ReadonlyMap<string, string>,
  held: ReadonlySet<string>,
): JoinedChats {
  const byId = new Map(sessions.map((session) => [session.id, session]))
  const left = new Map(byId)
  for (const id of held) left.delete(id)
  const listed = listedPlaces(places, boxGateways)
  for (const { sessionId } of places) {
    const shown = listed[sessionId]
    for (const gateway of boxGateways.values())
      left.delete(qualifyEntityId(gateway, sessionId))
    const home = byId.get(sessionId)
    if (home && shown !== sessionId)
      left.set(sessionId, inItsProject(shown, home, byId.get(shown)))
  }
  return { sessions: [...left.values()], listed }
}

export function placeOfChat(
  places: Readonly<Record<string, ChatPlace>>,
  sessionId: string,
): ChatPlace | undefined {
  const { rawId } = parseQualifiedId(sessionId)
  return Object.hasOwn(places, rawId) ? places[rawId] : undefined
}
