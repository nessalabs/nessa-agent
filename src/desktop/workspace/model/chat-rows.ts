import { knownAs, runsOn, type ChatRoutes } from "./chat-place"
import { LOCAL_GATEWAY_ID, parseQualifiedId, qualifyEntityId } from "./gateway-id"
import { forgotten, remembered, removedAt, type Removal } from "./retention"
import type { Transcript } from "./transcript"
import type { SessionSummary } from "./workspace-index"

interface Copy {
  readonly row: SessionSummary
  readonly heardAt: number
  readonly isFiled: boolean
}

interface Issued {
  readonly from: string
  readonly revision: number
}

interface Conversation {
  readonly gatewayId: string
  readonly before: number
  readonly last: number
}

export interface ChatRows {
  readonly copies: Readonly<Record<string, Copy>>
  readonly removals: readonly Removal[]
  readonly folded: ReadonlySet<string>
  readonly channels: ReadonlyMap<string, string | undefined>
  readonly issued: Readonly<Record<string, Issued>>
  readonly conversations: Readonly<Record<string, Conversation>>
  readonly clock: number
  readonly listedAt: number
}

export type RowUpdate =
  | { readonly kind: "session"; readonly session: SessionSummary }
  | {
      readonly kind: "session-removed"
      readonly sessionId: string
      readonly revision: number
    }

export type RowStep<T> = readonly [rows: ChatRows, said: T]

export const noChatRows: ChatRows = {
  copies: {},
  removals: [],
  folded: new Set(),
  channels: new Map(),
  issued: {},
  conversations: {},
  clock: 0,
  listedAt: 0,
}

export function listAsked(rows: ChatRows): RowStep<number> {
  const clock = rows.clock + 1
  return [{ ...rows, clock }, clock]
}

export function listHeard(
  rows: ChatRows,
  routes: ChatRoutes,
  {
    asked,
    sessions,
    folded,
    channels,
  }: {
    readonly asked: number
    readonly channels: ReadonlyMap<string, string | undefined>
    readonly sessions: readonly SessionSummary[]
    readonly folded: ReadonlySet<string>
  },
): RowStep<readonly SessionSummary[]> {
  const next =
    asked < rows.listedAt
      ? rows
      : { ...withList(rows, asked, sessions), folded, channels }
  return rowsShown(next, routes, Object.keys(next.copies))
}

function withList(
  rows: ChatRows,
  asked: number,
  sessions: readonly SessionSummary[],
): ChatRows {
  const clock = rows.clock + 1
  const copies: Record<string, Copy> = {}
  for (const session of sessions) {
    if (isRemoved(rows, session)) continue
    const held = copyOf(rows, session.id)
    copies[session.id] =
      held && held.row.revision > session.revision
        ? {
            ...held,
            row: { ...held.row, channelId: session.channelId },
            isFiled: true,
          }
        : { row: session, heardAt: clock, isFiled: true }
  }
  for (const [id, copy] of Object.entries(rows.copies))
    if (copy.heardAt > asked && !Object.hasOwn(copies, id)) copies[id] = copy
  return { ...rows, copies, clock, listedAt: asked }
}

export function rowHeard(
  rows: ChatRows,
  routes: ChatRoutes,
  update: RowUpdate,
): RowStep<RowUpdate | null> {
  return update.kind === "session"
    ? copyHeard(rows, routes, update.session)
    : copyRemoved(rows, routes, update)
}

function copyHeard(
  rows: ChatRows,
  routes: ChatRoutes,
  session: SessionSummary,
): RowStep<RowUpdate | null> {
  if (isRemoved(rows, session)) return [rows, null]
  const { id } = session
  const held = copyOf(rows, id)
  const clock = rows.clock + 1
  const row = held && held.row.revision > session.revision ? held.row : session
  const next: ChatRows = {
    ...rows,
    clock,
    removals: forgotten(rows.removals, id),
    copies: {
      ...rows.copies,
      [id]: { row, heardAt: clock, isFiled: held?.isFiled ?? false },
    },
  }
  return told(next, routes, shownFor(routes, id))
}

function copyRemoved(
  rows: ChatRows,
  routes: ChatRoutes,
  { sessionId, revision }: Extract<RowUpdate, { kind: "session-removed" }>,
): RowStep<RowUpdate | null> {
  const held = copyOf(rows, sessionId)
  if (held && held.row.revision > revision) return [rows, null]
  const { [sessionId]: _gone, ...copies } = rows.copies
  const next: ChatRows = {
    ...rows,
    copies,
    removals: remembered(rows.removals, { sessionId, revision }),
  }
  const shown = shownFor(routes, sessionId)
  if (shown !== sessionId) return told(next, routes, shown)
  const issued = issue(next, sessionId, `removed ${revision}`, revision)
  return [
    { ...next, issued: { ...next.issued, [sessionId]: issued } },
    { kind: "session-removed", sessionId, revision: issued.revision },
  ]
}

export function chatsMoved(
  rows: ChatRows,
  before: ChatRoutes,
  after: ChatRoutes,
): RowStep<readonly SessionSummary[]> {
  return rowsShown(rows, after, movedBetween(before, after))
}

export function movedBetween(before: ChatRoutes, after: ChatRoutes): readonly string[] {
  return [...new Set([...before.placed, ...after.placed])].filter(
    (id) =>
      before.placed.has(id) !== after.placed.has(id) ||
      before.away.get(id) !== after.away.get(id),
  )
}

export function conversationHeard(
  rows: ChatRows,
  routes: ChatRoutes,
  gatewayId: string,
  transcript: Transcript,
): RowStep<Transcript | null> {
  const sessionId = knownAs(routes, gatewayId, transcript.sessionId)
  if (runsOn(routes, sessionId).gatewayId !== gatewayId) return [rows, null]
  if (parseQualifiedId(sessionId).gatewayId !== LOCAL_GATEWAY_ID)
    return [rows, { ...transcript, sessionId, gatewayId }]
  const held = own(rows.conversations, sessionId)
  const before =
    held === undefined ? 0 : held.gatewayId === gatewayId ? held.before : held.last
  const revision = before + transcript.revision
  const conversation = {
    gatewayId,
    before,
    last: Math.max(held?.last ?? 0, revision),
  }
  return [
    { ...rows, conversations: { ...rows.conversations, [sessionId]: conversation } },
    { ...transcript, gatewayId, revision },
  ]
}

function shownFor(routes: ChatRoutes, id: string): string {
  const { gatewayId, rawId } = parseQualifiedId(id)
  return knownAs(routes, gatewayId, rawId)
}

function rowsShown(
  rows: ChatRows,
  routes: ChatRoutes,
  ids: readonly string[],
): RowStep<readonly SessionSummary[]> {
  const issued: Record<string, Issued> = { ...rows.issued }
  const shown: SessionSummary[] = []
  for (const id of ids) {
    const row = rowOf(rows, routes, id)
    if (!row) continue
    issued[id] = issue(rows, id, row.from, row.atLeast)
    shown.push({ ...row.session, revision: issued[id].revision })
  }
  return [{ ...rows, issued }, shown]
}

function told(rows: ChatRows, routes: ChatRoutes, id: string): RowStep<RowUpdate | null> {
  const [next, [session]] = rowsShown(rows, routes, [id])
  return [next, session ? { kind: "session", session } : null]
}

function rowOf(
  rows: ChatRows,
  routes: ChatRoutes,
  id: string,
):
  | {
      readonly session: SessionSummary
      readonly from: string
      readonly atLeast: number
    }
  | undefined {
  const copy = copyOf(rows, id)
  if (!copy || shownFor(routes, id) !== id || isUnfiled(rows, routes, copy))
    return undefined
  const home = copy.row
  if (rows.folded.has(id) && !routes.placed.has(id)) return undefined
  const atLeast = home.revision
  const gatewayId = routes.away.get(id)
  if (gatewayId === undefined)
    return { session: home, from: `home ${home.revision}`, atLeast }
  const there = copyOf(rows, qualifyEntityId(gatewayId, id))?.row
  const { channelId, title, pinned, startedAt } = home
  return {
    session: {
      ...(there ?? home),
      id,
      gatewayId,
      channelId,
      title,
      pinned,
      startedAt,
    },
    from: `${gatewayId} ${home.revision} ${there?.revision ?? 0}`,
    atLeast,
  }
}

function isUnfiled(
  { channels }: ChatRows,
  routes: ChatRoutes,
  { row, isFiled }: Copy,
): boolean {
  const { gatewayId, rawId } = parseQualifiedId(row.id)
  const isKnown = channels.has(row.channelId) && channels.get(row.channelId) !== rawId
  return !isFiled && routes.boxes.has(gatewayId) && !isKnown
}

function issue(rows: ChatRows, id: string, from: string, atLeast: number): Issued {
  const last = own(rows.issued, id)
  if (last?.from === from) return last
  return { from, revision: Math.max(atLeast, (last?.revision ?? 0) + 1) }
}

function isRemoved({ removals }: ChatRows, session: SessionSummary): boolean {
  const at = removedAt(removals, session.id)
  return at !== undefined && at >= session.revision
}

function copyOf({ copies }: ChatRows, id: string): Copy | undefined {
  return own(copies, id)
}

function own<T>(record: Readonly<Record<string, T>>, id: string): T | undefined {
  return Object.hasOwn(record, id) ? record[id] : undefined
}
