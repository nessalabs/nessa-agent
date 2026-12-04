/**
 * Sharing over the window's gateway client: `client.shares` read into the
 * shares model's words, and the shared chat the person it is shared with
 * opens, followed through the window's one conversation reader. Every change names the revision the window read; every
 * refusal is passed on as the client raised it, so the window shows the
 * gateway's reason and reads again. Nothing here decides who may share or
 * what a share allows.
 */
import type {
  ConversationApi,
  IssueApi,
  IssueReadResult,
  ShareApi,
  ShareView,
} from "@nessa/client"
import {
  NessaConversationMutationError,
  NessaRpcError,
  prepareSubmission,
} from "@nessa/client"
import type { ConversationWatcher, Transcript } from "../../workspace"
import {
  hasEnded,
  type Candidates,
  type Share,
  type ShareAccess,
  type SharedWork,
  type SharesRead,
  type ShareSubject,
} from "../model/shares"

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
  for (let each: unknown = error; each instanceof Error; each = each.cause)
    if (each instanceof NessaRpcError) return lostCodes.has(each.code)
  return false
}

/** Who hears a followed shared chat. */
export interface ChatFollower {
  /** The whole chat, as it is now. */
  transcript(transcript: Transcript): void
  /**
   * The gateway refused the chat to this person. Following goes on, slower:
   * a refusal may be a session the gateway is renewing, so only a newer read
   * of what is shared with the person decides that access ended.
   */
  lost(evidence: unknown): void
}

/** What sharing asks of the window's gateway client. */
export interface SharesClient {
  readonly shares: ShareApi
  readonly conversation: Pick<ConversationApi, "submit"> &
    Partial<Pick<ConversationApi, "message">>
  readonly issues: Pick<IssueApi, "read" | "readText" | "comment">
}

/** The window's one reader of conversations (`GatewaySource.watch`). */
export interface ChatReader {
  watch(conversationId: string, watcher: ConversationWatcher): () => void
  /** Reads the page of turns before those a watched chat holds. */
  loadEarlier?(conversationId: string): Promise<boolean>
}

/** The most pages of `share.received` one read walks (32 shares each). */
export const RECEIVED_PAGES = 8

export interface ShareChange {
  readonly work: SharedWork
  readonly subject: ShareSubject
  /** `null` stops the share. */
  readonly access: ShareAccess | null
  readonly endsAtMs?: number
  /** The revision the window read the share at; absent for a new one. */
  readonly expectedRevision?: number
}

/** What the person does in a shared chat they opened. */
export interface ChatSteps {
  /** A comment the person leaves: kept beside the chat, never handed to its agent by this window. */
  comment(text: string): Promise<void>
  /** A message the person sends to the chat's agent (Can use). */
  send(text: string): Promise<void>
}

export interface SharesGateway {
  list(work: SharedWork): Promise<SharesRead>
  /** What is shared with the person, reading at most `pages` pages. */
  received(pages?: number): Promise<SharesRead>
  /** The organization's people and teams; with `query`, only those it matches. */
  candidates(query?: string): Promise<Candidates>
  change(change: ShareChange): Promise<void>
  /**
   * Follows a shared chat until the returned stop is called, through the
   * window's own conversation reader: `transcript` hears the chat as the
   * gateway lets this person see it, first as it is and then after each
   * change; `lost` hears each refusal, and following goes on.
   */
  followChat(conversationId: string, follower: ChatFollower): () => void
  /**
   * Reads the turns before those a followed chat shows (its transcript's
   * `history.earlier`); they arrive as its next transcript.
   */
  earlierChat(conversationId: string): Promise<boolean>
  /**
   * The steps the person takes in one open shared chat. A send whose answer
   * was lost is held by these steps only, so closing the chat forgets it.
   */
  chatSteps(conversationId: string): ChatSteps
  /**
   * A shared issue and its timeline, read on its owner's board: the newest
   * entries, or with `before` the entries older than that one.
   */
  readIssue(
    issueId: string,
    owner: ShareSubject,
    before?: string,
  ): Promise<IssueReadResult>
  /**
   * The whole body of one comment on a shared issue, for an entry the
   * timeline read cut short (`bodyCut`).
   */
  readComment(issueId: string, owner: ShareSubject, entryId: string): Promise<string>
  /** A comment on a shared issue (Can comment or Can use). */
  commentIssue(issueId: string, owner: ShareSubject, body: string): Promise<void>
}

function shareFrom(view: ShareView, nowMs: number): Share {
  return {
    work: { kind: view.resource.kind, id: view.resource.id },
    subject: { kind: view.subject.kind, id: view.subject.id },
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

export function sharesGateway({
  connected,
  chats,
  newId = () => crypto.randomUUID(),
}: {
  connected: () => Promise<SharesClient>
  chats: ChatReader
  newId?: () => string
}): SharesGateway {
  return {
    async list(work) {
      const { shares } = await connected()
      const read = await shares.list(work)
      return {
        shares: read.shares.map((view) => shareFrom(view, read.serverNowMs)),
        nowMs: read.serverNowMs,
      }
    },
    async received(pages = RECEIVED_PAGES) {
      const { shares } = await connected()
      const all: Share[] = []
      let nowMs = 0
      let cursor: Parameters<ShareApi["received"]>[0]
      for (let page = 0; page < pages; page += 1) {
        const read = await shares.received(cursor)
        nowMs = Math.max(nowMs, read.serverNowMs)
        all.push(...read.shares.map((view) => shareFrom(view, read.serverNowMs)))
        cursor = read.next
        if (!cursor) break
      }
      return { shares: all, nowMs, ...(cursor ? { more: true } : {}) }
    },
    async candidates(query) {
      const { shares } = await connected()
      const read = await shares.candidates(query)
      return {
        people: read.people.map((person) => ({
          id: person.principalId,
          you: person.you,
        })),
        teams: read.teams.map((team) => ({
          id: team.id,
          name: team.name,
          people: team.people,
        })),
        complete: read.complete,
      }
    },
    async change({ work, subject, access, endsAtMs, expectedRevision }) {
      const { shares } = await connected()
      const revision = expectedRevision === undefined ? {} : { expectedRevision }
      if (access === null)
        await shares.revoke({ requestId: newId(), resource: work, subject, ...revision })
      else
        await shares.grant({
          requestId: newId(),
          resource: work,
          subject,
          access,
          ...(endsAtMs === undefined ? {} : { endsAtMs }),
          ...revision,
        })
    },
    followChat(conversationId, { transcript, lost }) {
      return chats.watch(conversationId, { transcript, refused: lost })
    },
    earlierChat(conversationId) {
      return chats.loadEarlier?.(conversationId) ?? Promise.resolve(false)
    },
    chatSteps(conversationId) {
      const unsettled = new Map<string, { text: string; retry: () => Promise<unknown> }>()
      /**
       * One send of `text`: a send whose answer was lost is sent again by the
       * same command, with its first identity, so the gateway answers the
       * first one rather than taking a second. A known answer settles it.
       */
      const once = async (key: string, text: string, fresh: () => Promise<void>) => {
        const held = unsettled.get(key)
        try {
          await (held?.text === text ? held.retry() : fresh())
          unsettled.delete(key)
        } catch (error) {
          if (error instanceof NessaConversationMutationError && error.uncertain)
            unsettled.set(key, { text, retry: () => error.retry() })
          else unsettled.delete(key)
          throw error
        }
      }
      return {
        comment: (text) =>
          once("comment", text, async () => {
            const { conversation } = await connected()
            if (!conversation.message) throw new Error("This gateway takes no comments")
            await conversation.message(conversationId, text, "record_only", {
              requestId: newId(),
            })
          }),
        send: (text) =>
          once("send", text, async () => {
            const { conversation } = await connected()
            await conversation.submit(
              prepareSubmission({
                conversationId,
                text,
                mode: "queued",
                executionId: newId(),
                requestId: newId(),
              }),
            )
          }),
      }
    },
    async readIssue(issueId, owner, before) {
      const { issues } = await connected()
      return issues.read(issueId, before === undefined ? { owner } : { owner, before })
    },
    async readComment(issueId, owner, entryId) {
      const { issues } = await connected()
      const answer = await issues.readText({
        owner,
        issue: issueId,
        entryId,
        field: "body",
      })
      return answer.text
    },
    async commentIssue(issueId, owner, body) {
      const { issues } = await connected()
      await issues.comment({ owner, issue: issueId, body })
    },
  }
}
