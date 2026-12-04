/**
 * Sharing over the window's gateway client: `client.shares` read into the
 * shares model's words, and the shared chat the person it is shared with
 * opens, read and followed through `client.conversation` and the client's
 * event stream. Every change names the revision the window read; every
 * refusal is passed on as the client raised it, so the window shows the
 * gateway's reason and reads again. Nothing here decides who may share or
 * what a share allows.
 */
import type {
  ConversationApi,
  ConversationView,
  IssueApi,
  IssueReadResult,
  ShareApi,
  ShareView,
  ThreadSubscription,
} from "@nessa/client"
import {
  NessaConversationMutationError,
  NessaRpcError,
  NessaThreadSubscriptionError,
  prepareSubmission,
} from "@nessa/client"
import {
  hasEnded,
  type Candidates,
  type Share,
  type ShareAccess,
  type SharedWork,
  type SharesRead,
  type ShareSubject,
} from "../model/shares"

const followRetryMs = 1_000
const followRetryMaxMs = 30_000

const lostCodes = new Set([
  "forbidden",
  "unauthorized",
  "conversation_not_found",
  "conversation_deleted",
  "issue_not_found",
  "project_not_found",
])

/**
 * A refusal that means the person no longer reaches the work: a call the
 * gateway refused, or a chat's stream it ended as refused, for one of the
 * codes that say access is gone.
 */
export function lostAccess(error: unknown): boolean {
  for (let each: unknown = error; each instanceof Error; each = each.cause) {
    if (each instanceof NessaRpcError) return lostCodes.has(each.code)
    if (each instanceof NessaThreadSubscriptionError)
      return each.end.reason === "refused" && lostCodes.has(each.end.code ?? "")
  }
  return false
}

/** What sharing asks of the window's gateway client. */
export interface SharesClient {
  readonly shares: ShareApi
  readonly conversation: Pick<ConversationApi, "read" | "submit"> &
    Partial<Pick<ConversationApi, "message">>
  readonly issues: Pick<IssueApi, "read" | "comment">
  subscribe(threadId: string): Promise<ThreadSubscription>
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

export interface SharesGateway {
  list(work: SharedWork): Promise<SharesRead>
  /** What is shared with the person, reading at most `pages` pages. */
  received(pages?: number): Promise<SharesRead>
  /** The organization's people and teams; with `query`, only those it matches. */
  candidates(query?: string): Promise<Candidates>
  change(change: ShareChange): Promise<void>
  /** The shared chat as the gateway reads it for this person now. */
  readChat(conversationId: string): Promise<ConversationView>
  /**
   * Hears each change to a shared chat until the returned stop is called.
   * Each time the stream opens, `onChange` reads the chat again, so nothing
   * between the last read and the stream's start is missed. A stream that
   * ends for any other reason than lost access is opened again; `onLost` hears the
   * one refusal that means the person no longer reaches it, and nothing
   * follows it.
   */
  followChat(
    conversationId: string,
    onChange: () => void,
    onLost: (error: unknown) => void,
  ): () => void
  /** A comment the person leaves: kept beside the chat, never handed to its agent by this window. */
  comment(conversationId: string, text: string): Promise<void>
  /** A message the person sends to the chat's agent (Can use). */
  send(conversationId: string, text: string): Promise<void>
  /** A shared issue and its timeline, read on its owner's board. */
  readIssue(issueId: string, owner: ShareSubject): Promise<IssueReadResult>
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
  newId = () => crypto.randomUUID(),
}: {
  connected: () => Promise<SharesClient>
  newId?: () => string
}): SharesGateway {
  const unsettled = new Map<string, { text: string; retry: () => Promise<unknown> }>()
  /**
   * One send of `text`: a send whose answer was lost is sent again by the
   * same command, with its first identity, so the gateway answers the first
   * one rather than taking a second. A known answer, either way, settles it.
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
    async readChat(conversationId) {
      const { conversation } = await connected()
      return conversation.read(conversationId)
    },
    followChat(conversationId, onChange, onLost) {
      let stopped = false
      let subscription: ThreadSubscription | undefined
      let wake: (() => void) | undefined
      const pause = (ms: number) =>
        new Promise<void>((done) => {
          const timer = setTimeout(done, ms)
          wake = () => {
            clearTimeout(timer)
            done()
          }
        })
      void (async () => {
        for (let attempt = 0; !stopped; attempt += 1) {
          let ended: unknown
          try {
            const client = await connected()
            subscription = await client.subscribe(conversationId)
            if (stopped) break
            onChange()
            for await (const _batch of subscription) {
              if (stopped) break
              attempt = 0
              onChange()
            }
          } catch (error) {
            ended = error
          }
          if (stopped) break
          if (lostAccess(ended)) {
            onLost(ended)
            return
          }
          await pause(Math.min(followRetryMs * 2 ** attempt, followRetryMaxMs))
        }
        await subscription?.close()
      })()
      return () => {
        stopped = true
        wake?.()
        void subscription?.close()
      }
    },
    comment(conversationId, text) {
      return once(`comment:${conversationId}`, text, async () => {
        const { conversation } = await connected()
        if (!conversation.message) throw new Error("This gateway takes no comments")
        await conversation.message(conversationId, text, "record_only", {
          requestId: newId(),
        })
      })
    },
    send(conversationId, text) {
      return once(`send:${conversationId}`, text, async () => {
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
      })
    },
    async readIssue(issueId, owner) {
      const { issues } = await connected()
      return issues.read(issueId, { owner })
    },
    async commentIssue(issueId, owner, body) {
      const { issues } = await connected()
      await issues.comment({ owner, issue: issueId, body })
    },
  }
}
