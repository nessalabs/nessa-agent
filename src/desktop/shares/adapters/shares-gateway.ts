import {
  isRefusal,
  refusalCode,
  ShareErrorCode,
  type ClientGroups,
  type ConversationSummary,
  type ShareCandidatesResult,
  type ShareReceivedResult,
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

/** One chat of a shared project, as `share.chats` answers it on the wire. */
export type SharedChatSummary = ConversationSummary

const lostCodes = new Set([
  "forbidden",
  "unauthorized",
  "conversation_not_found",
  "conversation_deleted",
  "issue_not_found",
  "issue_not_permitted",
  "project_not_found",
])

/** A call the gateway refused for one of the codes that say access is gone. */
export function lostAccess(error: unknown): boolean {
  const code = refusalCode(error)
  return code !== undefined && lostCodes.has(code)
}

export type SharesCalls = Pick<ClientGroups, "sharing">

const refusals: Readonly<Record<ShareErrorCode | "forbidden", ShareRefusal>> = {
  forbidden: "forbidden",
  [ShareErrorCode.InvalidRequest]: "invalid",
  [ShareErrorCode.ShareNotFound]: "share-gone",
  [ShareErrorCode.ShareSubjectNotFound]: "subject-gone",
  [ShareErrorCode.ShareChanged]: "changed",
  [ShareErrorCode.ShareCapacity]: "full",
  [ShareErrorCode.ShareStoreUnavailable]: "unavailable",
}

function refusedShare(error: unknown): unknown {
  if (!isRefusal(error, "share.grant") && !isRefusal(error, "share.revoke")) return error
  return Object.hasOwn(refusals, error.code)
    ? new ShareRefused(refusals[error.code as keyof typeof refusals], error)
    : error
}

/** The window's one owner of conversations (`GatewaySource`), which holds the guest chats. */
export interface GuestChats {
  guests(chats: readonly GuestChat[]): void
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
}

export interface ShareChange {
  readonly work: SharedWork
  readonly subject: ShareSubject
  /** `null` stops the share. */
  readonly access: ShareAccess | null
  readonly endsAtMs?: number
  /** The revision the window read the share at; absent for a new one. */
  readonly expectedRevision?: number
}

export interface SharesGateway {
  list(work: SharedWork): Promise<SharesRead>
  /** What is shared with the person, reading at most `pages` pages. */
  received(pages?: number): Promise<SharesRead>
  /** The organization's people and teams; with `query`, only those it matches. */
  candidates(query?: string): Promise<Candidates>
  change(change: ShareChange): Promise<void>
  /** The chats of a project shared with the person that a share reaches now (`share.chats`). */
  chats(
    channelId: string,
  ): Promise<{ rows: readonly SharedChatSummary[]; complete: boolean }>
  /** The chats shared with the person, as guest chats of the window's own conversations. */
  guests(chats: readonly GuestChat[]): void
  /** Hears each refusal of a guest chat: a read of its subscription, a note or a message. */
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

/** What is shared with the person on the gateway `shares` speaks to, reading at most `pages` pages. */
export async function readReceived(
  { sharing }: SharesCalls,
  pages = RECEIVED_PAGES,
): Promise<SharesRead> {
  const all: Share[] = []
  let nowMs = 0
  let cursor: ShareReceivedResult["next"]
  for (let page = 0; page < pages; page += 1) {
    const read = await sharing.listReceivedShares(cursor ? { cursor } : {})
    nowMs = Math.max(nowMs, read.serverNowMs)
    all.push(...read.shares.map((view) => shareFrom(view, read.serverNowMs)))
    cursor = read.next
    if (!cursor) break
  }
  return { shares: all, nowMs, ...(cursor ? { more: true } : {}) }
}

/** The chats of one project shared with the person, on the gateway `shares` speaks to (`share.chats`). */
export async function readChats(
  { sharing }: SharesCalls,
  channelId: string,
): Promise<{ rows: readonly SharedChatSummary[]; complete: boolean }> {
  const read = await sharing.listShareSessions({ channelId })
  return { rows: read.chats, complete: read.complete }
}

/** The organization the Mac is linked to, as the window reaches it: who is in it. */
export interface LinkedOrganization {
  readonly organizationId: string
  readonly name: string
  candidates(query?: string): Promise<ShareCandidatesResult>
}

function candidatesFrom(
  read: ShareCandidatesResult,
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

export function sharesGateway({
  connected,
  chats,
  linked = async () => undefined,
  changed = () => {},
}: {
  connected: () => Promise<SharesCalls>
  chats: GuestChats
  /** The organization the Mac is linked to and the window is signed in to, if any. */
  linked?: () => Promise<LinkedOrganization | undefined>
  /** Told after each change the gateway answered, applied or not. */
  changed?: () => void
}): SharesGateway {
  return {
    async list(work) {
      const { sharing } = await connected()
      const read = await sharing.listShares({ resource: work })
      return {
        shares: read.shares.map((view) => shareFrom(view, read.serverNowMs)),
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
      const own = candidatesFrom(read)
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
      const revision = expectedRevision === undefined ? {} : { expectedRevision }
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
