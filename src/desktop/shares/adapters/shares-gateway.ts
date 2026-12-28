import {
  isRefusal,
  refusalCode,
  ShareErrorCode,
  type ClientGroups,
  type SessionSummary,
  type ShareCandidateOrganization,
  type SharesGetCandidatesResult,
  type SharesListReceivedResult,
  type ShareView,
} from "@nessa/client/internal"
import type { GuestChat } from "../../workspace"
import { personName } from "../../../conversation"
import {
  RECEIVED_PAGES,
  hasEnded,
  type CandidateOrganization,
  type Candidates,
  type Share,
  type ShareAccess,
  type SharedWork,
  type SharesRead,
  type ShareSubject,
} from "../model/shares"
import { ShareRefused, type ShareRefusal } from "../model/share-refusal"

export type SharedChatSummary = SessionSummary

const lostCodes: ReadonlySet<string> = new Set([
  "not_allowed",
  "not_signed_in",
  "session_not_found",
  "session_deleted",
  "issue_not_found",
  "not_allowed",
  "project_not_found",
])

export function lostAccess(error: unknown): boolean {
  const code = refusalCode(error)
  return code !== undefined && lostCodes.has(code)
}

export type SharesCalls = Pick<ClientGroups, "sharing">

const refusals: Readonly<Record<ShareErrorCode | "not_allowed", ShareRefusal>> = {
  not_allowed: "not_allowed",
  [ShareErrorCode.InvalidRequest]: "invalid",
  [ShareErrorCode.ShareNotFound]: "share-gone",
  [ShareErrorCode.ShareSubjectNotFound]: "subject-gone",
  [ShareErrorCode.RevisionMoved]: "changed",
  [ShareErrorCode.ShareLimitReached]: "full",
  [ShareErrorCode.Unavailable]: "unavailable",
}

function refusedShare(error: unknown): unknown {
  if (!isRefusal(error, "shares.set") && !isRefusal(error, "shares.revoke")) return error
  return Object.hasOwn(refusals, error.code)
    ? new ShareRefused(refusals[error.code as keyof typeof refusals], error)
    : error
}

export interface GuestChats {
  guests(chats: readonly GuestChat[]): void
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
}

export interface ShareChange {
  readonly work: SharedWork
  readonly subject: ShareSubject
  readonly access: ShareAccess | null
  readonly endsAtMs?: number
  readonly expectedRevision?: number
}

export interface SharesGateway {
  list(work: SharedWork): Promise<SharesRead>
  received(pages?: number): Promise<SharesRead>
  candidates(query?: string): Promise<Candidates>
  change(change: ShareChange): Promise<void>
  chats(
    channelId: string,
  ): Promise<{ rows: readonly SharedChatSummary[]; complete: boolean }>
  guests(chats: readonly GuestChat[]): void
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
}

function shareFrom(view: ShareView, nowMs: number): Share {
  return {
    work: { kind: view.resource.kind, id: view.resource.id },
    subject: {
      kind: view.subject.kind,
      id: view.subject.id,
      ...(view.subject.organizationId === undefined
        ? {}
        : { organizationId: view.subject.organizationId }),
    },
    access: view.access,
    ...(view.endsAtMs === undefined ? {} : { endsAtMs: view.endsAtMs }),
    ended: hasEnded(view.endsAtMs, nowMs),
    revision: view.revision,
    ...(view.title === undefined ? {} : { title: view.title }),
    ...(view.owner === undefined
      ? {}
      : {
          owner: {
            kind: view.owner.kind === "group" ? "group" : "person",
            id: view.owner.id,
          },
        }),
    ...(view.lead === undefined ? {} : { lead: view.lead }),
  }
}

export async function readReceived(
  { sharing }: SharesCalls,
  pages = RECEIVED_PAGES,
): Promise<SharesRead> {
  const all: Share[] = []
  let nowMs = 0
  let cursor: SharesListReceivedResult["next"]
  for (let page = 0; page < pages; page += 1) {
    const read = await sharing.listReceivedShares(cursor ? { after: cursor } : {})
    nowMs = Math.max(nowMs, read.serverNowMs)
    all.push(...read.items.map((view) => shareFrom(view, read.serverNowMs)))
    cursor = read.next
    if (!cursor) break
  }
  return { shares: all, nowMs, ...(cursor ? { more: true } : {}) }
}

export async function readChats(
  { sharing }: SharesCalls,
  channelId: string,
): Promise<{ rows: readonly SharedChatSummary[]; complete: boolean }> {
  const read = await sharing.listShareSessions({ projectId: channelId })
  return { rows: read.items, complete: read.complete }
}

export interface LinkedOrganization {
  readonly organizationId: string
  readonly name: string
  candidates(query?: string): Promise<SharesGetCandidatesResult>
}

function candidatesFrom(
  read: SharesGetCandidatesResult,
  organization?: CandidateOrganization,
): Candidates {
  const where = organization ? { organization } : {}
  return {
    people: read.people.map((person) => ({
      id: person.principalId,
      name: personName(person),
      you: person.you,
      ...where,
    })),
    teams: read.teams.map((team) => ({
      id: team.id,
      name: team.name,
      people: team.people,
      ...where,
    })),
    complete: read.complete,
  }
}

function candidatesElsewhere({
  organization: { organization: organizationId, name },
  people,
  teams,
}: ShareCandidateOrganization): Pick<Candidates, "people" | "teams"> {
  const organization = { organizationId, name }
  return {
    people: people.map((person) => ({ ...person, you: false, organization })),
    teams: teams.map((team) => ({ ...team, organization })),
  }
}

export function sharesGateway({
  connected,
  chats,
  linked = async () => undefined,
  changed = () => {},
}: {
  connected: () => Promise<SharesCalls>
  chats: GuestChats
  linked?: () => Promise<LinkedOrganization | undefined>
  changed?: () => void
}): SharesGateway {
  return {
    async list(work) {
      const { sharing } = await connected()
      const read = await sharing.listShares({ resource: work })
      return {
        shares: read.items.map((view) => shareFrom(view, read.serverNowMs)),
        nowMs: read.serverNowMs,
      }
    },
    async received(pages = RECEIVED_PAGES) {
      return readReceived(await connected(), pages)
    },
    async candidates(query) {
      const { sharing } = await connected()
      const [read, organization] = await Promise.all([
        sharing.getShareCandidates(query ? { query } : {}),
        (async () => {
          const found = await linked()
          return found && { found, read: await found.candidates(query) }
        })().catch((error: unknown) => {
          console.warn("The linked organization's people were not read", error)
          return undefined
        }),
      ])
      const home = candidatesFrom(read)
      const elsewhere = (read.elsewhere ?? []).map(candidatesElsewhere)
      const own = {
        ...home,
        people: [...home.people, ...elsewhere.flatMap(({ people }) => people)],
        teams: [...home.teams, ...elsewhere.flatMap(({ teams }) => teams)],
      }
      if (!organization) return own
      const { found } = organization
      const theirs = candidatesFrom(organization.read, {
        organizationId: found.organizationId,
        name: found.name,
      })
      return {
        people: [...own.people, ...theirs.people],
        teams: [...own.teams, ...theirs.teams],
        complete: own.complete && theirs.complete,
      }
    },
    async change({ work, subject, access, endsAtMs, expectedRevision }) {
      const { sharing } = await connected()
      const revision =
        expectedRevision === undefined ? {} : { ifRevision: expectedRevision }
      const asked =
        access === null
          ? sharing.revokeShare({ resource: work, subject, ...revision })
          : sharing.setShare({
              resource: work,
              subject,
              access,
              ...(endsAtMs === undefined ? {} : { endsAtMs }),
              ...revision,
            })
      try {
        await asked
      } catch (error) {
        throw refusedShare(error)
      } finally {
        changed()
      }
    },
    async chats(channelId) {
      return readChats(await connected(), channelId)
    },
    guests: (held) => chats.guests(held),
    onGuestRefused: (listener) => chats.onGuestRefused(listener),
  }
}
