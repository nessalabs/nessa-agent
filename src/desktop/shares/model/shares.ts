import type { SessionSummary } from "../../workspace/model/workspace-index"

/**
 * Sharing a project, a chat or an issue with a person or a team, as the
 * window holds it: what the gateway last answered (`share.list`,
 * `share.received`, `share.candidates`) and the words a person reads for it.
 * The gateway owns every rule: who may share, whether a share lands, what
 * the person it is shared with may do. Whether a share has ended is the
 * gateway's clock, sent beside the shares (`nowMs`), never this window's.
 */

/** The most pages of `share.received` one read walks (32 shares each). */
export const RECEIVED_PAGES = 8

/** What a share lets its person do; each allows what the ones before it do. */
export type ShareAccess = "read" | "comment" | "use"

export const shareAccesses: readonly ShareAccess[] = ["read", "comment", "use"]

/**
 * Who a share is with: a person, or a team (a group, in the gateway's
 * words), of the gateway's own organization, or of the organization it is
 * linked to (`organizationId`).
 */
export interface ShareSubject {
  readonly kind: "person" | "group"
  readonly id: string
  readonly organizationId?: string
}

/** The work a share is on. */
export interface SharedWork {
  readonly kind: "channel" | "conversation" | "issue"
  readonly id: string
}

/** One share, as the gateway answered it. */
export interface Share {
  readonly work: SharedWork
  readonly subject: ShareSubject
  readonly access: ShareAccess
  readonly endsAtMs?: number
  /** Whether its end has passed, by the gateway's clock at the read. */
  readonly ended: boolean
  /** Its revision, which a change names. */
  readonly revision: number
  /** What the work is called now; absent when it is gone. */
  readonly title?: string
  /** Who owns the work now; absent when it is gone. */
  readonly owner?: ShareSubject
  /** A shared project's lead chat. */
  readonly lead?: string
}

/** One read of shares, with the gateway's clock at that read. */
export interface SharesRead {
  readonly shares: readonly Share[]
  readonly nowMs: number
  /** Whether the gateway has more shares than this read took. */
  readonly more?: boolean
}

/** The organization a candidate is in, when it is the one the Mac is linked to. */
export interface CandidateOrganization {
  readonly organizationId: string
  readonly name: string
}

/** A person of the organization, as `share.candidates` lists them. */
export interface CandidatePerson {
  readonly id: string
  readonly name: string
  readonly you: boolean
  readonly organization?: CandidateOrganization
}

/** A team of the organization, as `share.candidates` lists it. */
export interface CandidateTeam {
  readonly id: string
  readonly name: string
  readonly people: number
  readonly organization?: CandidateOrganization
}

/**
 * Who work can be shared with: the gateway's own people and teams, then
 * those of the organization the Mac is linked to, each read from that
 * organization's own gateway.
 */
export interface Candidates {
  readonly people: readonly CandidatePerson[]
  readonly teams: readonly CandidateTeam[]
  readonly complete: boolean
}

/** The subject a candidate person or team is shared with as. */
export function candidateSubject(
  kind: ShareSubject["kind"],
  candidate: CandidatePerson | CandidateTeam,
): ShareSubject {
  return candidate.organization
    ? { kind, id: candidate.id, organizationId: candidate.organization.organizationId }
    : { kind, id: candidate.id }
}

export const accessLabels: Record<ShareAccess, string> = {
  read: "Can read",
  comment: "Can comment",
  use: "Can use",
}

export function sameSubject(a: ShareSubject, b: ShareSubject): boolean {
  return a.kind === b.kind && a.id === b.id && a.organizationId === b.organizationId
}

export function subjectKey(subject: ShareSubject): string {
  return subject.organizationId === undefined
    ? `${subject.kind}:${subject.id}`
    : `${subject.kind}:${subject.organizationId}:${subject.id}`
}

export function sameWork(a: SharedWork, b: SharedWork): boolean {
  return a.kind === b.kind && a.id === b.id
}

/** Whether a share whose end is `endsAtMs` has ended by the gateway's `nowMs`. */
export function hasEnded(endsAtMs: number | undefined, nowMs: number): boolean {
  return endsAtMs !== undefined && endsAtMs <= nowMs
}

const dayFormat = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
})

/** "Wed 10 Dec", in the person's time zone. */
export function dayLabel(ms: number): string {
  return dayFormat.format(new Date(ms)).replace(",", "")
}

/** What a share row says on its right: "Can use · until Wed 10 Dec", "Ended Mon 1 Dec". */
export function shareStatus(share: Share): string {
  if (share.ended && share.endsAtMs !== undefined)
    return `Ended ${dayLabel(share.endsAtMs)}`
  const access = accessLabels[share.access]
  return share.endsAtMs === undefined
    ? access
    : `${access} · until ${dayLabel(share.endsAtMs)}`
}

export function personSubject(principalId: string): ShareSubject {
  const qualified = /^org:([^/]+)\/(.+)$/s.exec(principalId)
  return qualified
    ? { kind: "person", organizationId: qualified[1], id: qualified[2] }
    : { kind: "person", id: principalId }
}

export function knownSubjectName(
  subject: ShareSubject,
  candidates?: Candidates,
): string | undefined {
  const normalized =
    subject.kind === "person" && subject.organizationId === undefined
      ? personSubject(subject.id)
      : subject
  if (normalized.kind === "group")
    return candidates?.teams.find((team) =>
      sameSubject(candidateSubject("group", team), normalized),
    )?.name
  return candidates?.people.find((each) =>
    sameSubject(candidateSubject("person", each), normalized),
  )?.name
}

/** The name a person reads for who a share is with. */
export function subjectName(subject: ShareSubject, candidates?: Candidates): string {
  return (
    knownSubjectName(subject, candidates) ??
    (subject.kind === "group" ? "A team" : "Someone")
  )
}

/** The end of the day `ms` falls on, in the person's time zone. */
export function endOfDay(ms: number): number {
  const day = new Date(ms)
  day.setHours(23, 59, 59, 999)
  return day.getTime()
}

const dayMs = 24 * 60 * 60 * 1000

/** The end dates the Ends menu offers, from the person's `now`. */
export function endChoices(now: number): readonly { label: string; endsAtMs: number }[] {
  return [
    { label: "Until tomorrow", endsAtMs: endOfDay(now + dayMs) },
    { label: `Until ${dayLabel(now + 7 * dayMs)}`, endsAtMs: endOfDay(now + 7 * dayMs) },
    {
      label: `Until ${dayLabel(now + 30 * dayMs)}`,
      endsAtMs: endOfDay(now + 30 * dayMs),
    },
  ]
}

/** What the Ends control says for an end, or none. */
export function endLabel(endsAtMs: number | undefined): string {
  return endsAtMs === undefined ? "No end date" : `Until ${dayLabel(endsAtMs)}`
}

/** A date from a date field ("2026-12-10") as the end of that day, or undefined. */
export function endFromDateField(value: string): number | undefined {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value)
  if (!match) return undefined
  const day = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]))
  return Number.isNaN(day.getTime()) ? undefined : endOfDay(day.getTime())
}

/**
 * What the person it is shared with may do with a piece of work, by the
 * shares the newest `share.received` answer lists for it: the most any of
 * them that has not ended gives. A chat in a shared project is reached by
 * the project's shares too. `undefined` when none reaches it. This is what
 * the view offers; the gateway admits every step itself.
 */
/**
 * Whether a received share still reaches anything: not ended, and its work
 * still exists (the gateway names an owner only for work it still holds).
 * The one test every reading of what is shared with the person uses.
 */
export function inForce(share: Share): boolean {
  return !share.ended && share.owner !== undefined
}

export function offeredAccess(
  read: SharesRead,
  work: SharedWork,
  project?: string,
): ShareAccess | undefined {
  let best: ShareAccess | undefined
  for (const share of read.shares) {
    if (!inForce(share)) continue
    const reaches =
      sameWork(share.work, work) ||
      (project !== undefined &&
        share.work.kind === "channel" &&
        share.work.id === project)
    if (!reaches) continue
    if (best === undefined || rank(share.access) > rank(best)) best = share.access
  }
  return best
}

function rank(access: ShareAccess): number {
  return shareAccesses.indexOf(access)
}

/**
 * The pieces of work shared with the person, one row each, newest share
 * first, leaving out ended ones: Shared with you lists these. Several shares
 * on the same work (one to the person, one to their team) are one row with
 * the most access.
 */
export function receivedWork(read: SharesRead): readonly Share[] {
  const rows = new Map<string, Share>()
  for (const share of read.shares) {
    if (!inForce(share)) continue
    const key = `${share.work.kind}:${share.work.id}`
    const held = rows.get(key)
    if (!held || rank(share.access) > rank(held.access)) rows.set(key, share)
  }
  return [...rows.values()]
}

/**
 * The share that gives the person the most on one piece of work, by the
 * newest `share.received` answer: a share on the work itself, or, for a
 * chat, a share on the project it leads. Ended shares give nothing.
 */
export function reachingShare(read: SharesRead, work: SharedWork): Share | undefined {
  let best: Share | undefined
  for (const share of read.shares) {
    if (!inForce(share)) continue
    const reaches =
      sameWork(share.work, work) ||
      (work.kind === "conversation" &&
        share.work.kind === "channel" &&
        share.lead === work.id)
    if (!reaches) continue
    if (best === undefined || rank(share.access) > rank(best.access)) best = share
  }
  return best
}

/** A chat shared with the person, as the window's guest chats hold it. */
export interface GuestChatEntry<Row extends SharedChatRow = SharedChatRow> {
  readonly conversationId: string
  readonly title?: string
  readonly access: ShareAccess | "ended"
  readonly owner?: ShareSubject
  /** The project it leads, when a project's share names it as the lead. */
  readonly channelId?: string
  /** The chat's summary, when a shared project's `share.chats` listed it. */
  readonly row?: Row
}

/**
 * One chat of a shared project, as `share.chats` answered it: the model reads
 * only which chat it is and its title, and carries the rest of the row as it
 * came.
 */
export interface SharedChatRow {
  readonly conversationId: string
  readonly title?: string | null
}

/** One shared project's chats, as the newest `share.chats` answer the window took. */
export interface ProjectChatsRead<Row extends SharedChatRow = SharedChatRow> {
  /** Which read this is, counted by the window: a later one is newer. */
  readonly seq: number
  readonly rows: readonly Row[]
  /** Whether the answer left no chat out. */
  readonly complete: boolean
}

/**
 * A project's chats after an answer arrives, in any order. Only an answer
 * newer than the one held moves them: a complete one is the whole list, one
 * cut short adds to what was held and takes nothing away
 * (`SharedProject.tla`: `ListedIsNewest`, `ListedWasAnswered`).
 */
export function projectChatsAnswered<Row extends SharedChatRow>(
  held: ProjectChatsRead<Row> | undefined,
  answer: ProjectChatsRead<Row>,
): ProjectChatsRead<Row> {
  if (held !== undefined && answer.seq <= held.seq) return held
  if (answer.complete || held === undefined) return answer
  const rows = new Map(held.rows.map((row) => [row.conversationId, row]))
  for (const row of answer.rows) rows.set(row.conversationId, row)
  return { seq: answer.seq, rows: [...rows.values()], complete: false }
}

/**
 * What the window holds of one shared project's chats: the newest list it
 * took, and whether the newest `share.chats` read that settled failed.
 */
export interface ProjectChatsEntry<Row extends SharedChatRow = SharedChatRow> {
  readonly read?: ProjectChatsRead<Row>
  /** The number of the newest read, when it failed after the list held. */
  readonly failedSeq?: number
}

/** Every shared project's chats, by project. */
export type ProjectChats<Row extends SharedChatRow = SharedChatRow> = ReadonlyMap<
  string,
  ProjectChatsEntry<Row>
>

/**
 * The projects' chats after a `share.received` read. Only a whole read says
 * a project is no longer shared, so only a whole read lets go of its chats;
 * one cut short keeps every project it left out.
 */
export function projectChatsKept<Row extends SharedChatRow>(
  held: ProjectChats<Row>,
  received: SharesRead,
): ProjectChats<Row> {
  if (received.more) return held
  const shared = new Set(sharedProjects(received).map((share) => share.work.id))
  return [...held.keys()].every((id) => shared.has(id))
    ? held
    : new Map([...held].filter(([id]) => shared.has(id)))
}

/**
 * One project's chats after a numbered `share.chats` read settles, answered
 * or failed, in any order, while the newest `share.received` read does not
 * say the project stopped being shared. The list moves as `projectChatsAnswered` says;
 * the project says it failed exactly while the newest read that settled
 * failed, and the list it held stays.
 */
export function projectChatsSettled<Row extends SharedChatRow>(
  held: ProjectChats<Row>,
  received: SharesRead,
  channelId: string,
  settled: { readonly seq: number; readonly answer?: Omit<ProjectChatsRead<Row>, "seq"> },
): ProjectChats<Row> {
  if (
    !received.more &&
    !sharedProjects(received).some((share) => share.work.id === channelId)
  )
    return held
  const was: ProjectChatsEntry<Row> = held.get(channelId) ?? {}
  const read = settled.answer
    ? projectChatsAnswered(was.read, { seq: settled.seq, ...settled.answer })
    : was.read
  const failed = settled.answer
    ? was.failedSeq
    : Math.max(settled.seq, was.failedSeq ?? 0)
  const answeredSince = Math.max(read?.seq ?? 0, settled.answer ? settled.seq : 0)
  const failedSeq = failed !== undefined && failed > answeredSince ? failed : undefined
  if (read === was.read && failedSeq === was.failedSeq && held.has(channelId)) return held
  return new Map(held).set(channelId, {
    ...(read ? { read } : {}),
    ...(failedSeq === undefined ? {} : { failedSeq }),
  })
}

/** The projects shared with the person now, by the newest `share.received` read. */
export function sharedProjects(read: SharesRead): readonly Share[] {
  return receivedWork(read).filter((share) => share.work.kind === "channel")
}

/**
 * The chats shared with the person after a newer read of what is shared with
 * them: each chat a share in force reaches (a shared chat, or a shared
 * project's lead chat) at the most any of them gives; and each chat held
 * before that this read no longer reaches, which ended only when the read was
 * complete. A read cut short (`more`) may leave a share unlisted, so a chat
 * it leaves out keeps what it had.
 */
export function guestChats<Row extends SharedChatRow>(
  held: readonly GuestChatEntry<Row>[],
  read: SharesRead,
  projects: ProjectChats<Row> = new Map(),
): readonly GuestChatEntry<Row>[] {
  const next = new Map<string, GuestChatEntry<Row>>()
  for (const share of sharedProjects(read)) {
    for (const row of projects.get(share.work.id)?.read?.rows ?? []) {
      const work: SharedWork = { kind: "conversation", id: row.conversationId }
      const access = offeredAccess(read, work, share.work.id)
      if (access === undefined) continue
      next.set(row.conversationId, {
        conversationId: row.conversationId,
        access,
        ...(share.owner === undefined ? {} : { owner: share.owner }),
        row,
        ...(row.title ? { title: row.title } : {}),
      })
    }
  }
  for (const share of read.shares) {
    if (!inForce(share)) continue
    const conversationId =
      share.work.kind === "conversation"
        ? share.work.id
        : share.work.kind === "channel"
          ? share.lead
          : undefined
    if (conversationId === undefined) continue
    const was = next.get(conversationId)
    if (was?.row !== undefined) continue
    if (was && was.access !== "ended" && rank(was.access) >= rank(share.access)) continue
    next.set(conversationId, {
      conversationId,
      access: share.access,
      ...(share.owner === undefined ? {} : { owner: share.owner }),
      ...(share.title === undefined ? {} : { title: share.title }),
    })
  }
  for (const share of sharedProjects(read)) {
    const lead = share.lead === undefined ? undefined : next.get(share.lead)
    if (lead === undefined || lead.row !== undefined) continue
    const named = lead.title !== undefined && lead.title !== share.title
    next.set(lead.conversationId, {
      ...lead,
      channelId: share.work.id,
      title: named ? lead.title : `${share.title ?? "Untitled project"} lead`,
    })
  }
  for (const chat of held)
    if (!next.has(chat.conversationId))
      next.set(chat.conversationId, read.more ? chat : { ...chat, access: "ended" })
  return [...next.values()]
}

/**
 * The project's chats as its newest `share.chats` answer lists them, plus its
 * lead: the answer decides which chats belong, the window's guest chats only
 * describe them. A chat the owner archived or moved stays held as an ended
 * guest chat but leaves the list. `sessionOf` names each chat as the window
 * holds it: qualified by its gateway when that is not the window's own.
 */
export function listedChats(
  guests: Readonly<Record<string, SessionSummary>>,
  listed: ProjectChatsRead | undefined,
  lead: string | undefined,
  sessionOf: (conversationId: string) => string = (id) => id,
): readonly SessionSummary[] {
  const ids = new Set(listed?.rows.map((row) => row.conversationId) ?? [])
  if (lead !== undefined) ids.add(lead)
  return [...ids].flatMap((conversationId) => {
    const id = sessionOf(conversationId)
    const guest = Object.hasOwn(guests, id) ? guests[id] : undefined
    return guest ? [guest] : []
  })
}
