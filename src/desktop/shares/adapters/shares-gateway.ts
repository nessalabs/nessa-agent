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
  Subscription,
  SubscriptionApi,
  SubscriptionEnd,
  ConversationViewCursor,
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
/** A refused follow waits as if it had failed this often: ~16 s, then 30 s. */
const lostRetryFailures = 4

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
  if (isEnd(error)) return error.reason === "refused" && lostCodes.has(error.code ?? "")
  for (let each: unknown = error; each instanceof Error; each = each.cause) {
    if (each instanceof NessaRpcError) return lostCodes.has(each.code)
    if (each instanceof NessaThreadSubscriptionError)
      return each.end.reason === "refused" && lostCodes.has(each.end.code ?? "")
  }
  return false
}

function isEnd(value: unknown): value is SubscriptionEnd {
  return (
    typeof value === "object" &&
    value !== null &&
    !(value instanceof Error) &&
    "reason" in value &&
    typeof value.reason === "string"
  )
}

/** Who hears a followed shared chat. */
export interface ChatFollower {
  /** The whole chat, as it is now. */
  view(view: ConversationView): void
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
  readonly conversation: Pick<ConversationApi, "read" | "submit"> &
    Partial<Pick<ConversationApi, "message">>
  readonly issues: Pick<IssueApi, "read" | "comment">
  readonly subscriptions: Pick<SubscriptionApi, "view">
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
   * Follows a shared chat until the returned stop is called: `view` hears
   * the whole chat as the gateway lets this person see it, first as it is
   * and then after each change, through the same view subscription the
   * window's own chats use. A subscription that ends for any other reason
   * than lost access opens again from the last view it delivered; `lost`
   * hears each refused end, after which it opens again more slowly.
   */
  followChat(conversationId: string, follower: ChatFollower): () => void
  /**
   * The steps the person takes in one open shared chat. A send whose answer
   * was lost is held by these steps only, so closing the chat forgets it.
   */
  chatSteps(conversationId: string): ChatSteps
  /**
   * A shared issue and its timeline, read on its owner's board: the newest
   * entries, or with `before` the entries older than that one.
   */
  readIssue(issueId: string, owner: ShareSubject, before?: string): Promise<IssueReadResult>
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
    followChat(conversationId, { view, lost }) {
      let stopped = false
      let handle: Subscription | undefined
      let wake: (() => void) | undefined
      let after: ConversationViewCursor | undefined
      const abort = new AbortController()
      const pause = (ms: number) =>
        new Promise<void>((done) => {
          const timer = setTimeout(done, ms)
          wake = () => {
            clearTimeout(timer)
            done()
          }
        })
      const follow = (attempt: { delivered: boolean }) =>
        new Promise<unknown>((settle) => {
          void (async () => {
            try {
              const client = await connected()
              if (stopped) return settle(undefined)
              handle = await client.subscriptions.view(
                conversationId,
                {
                  view: (frame) => {
                    if (stopped) return
                    attempt.delivered = true
                    after = frame.cursor
                    view(frame.view)
                  },
                  ended: settle,
                },
                after === undefined
                  ? { signal: abort.signal }
                  : { after, signal: abort.signal },
              )
              if (stopped) {
                await handle.close()
                settle(undefined)
              }
            } catch (error) {
              if (error instanceof NessaRpcError && error.code === "cursor_ahead")
                after = undefined
              settle(error)
            }
          })()
        })
      void (async () => {
        for (let failures = 0; !stopped;) {
          const attempt = { delivered: false }
          const ended = await follow(attempt)
          if (stopped) return
          if (lostAccess(ended)) {
            lost(ended)
            failures = Math.max(failures + 1, lostRetryFailures)
          } else failures = attempt.delivered ? 0 : failures + 1
          await pause(Math.min(followRetryMs * 2 ** failures, followRetryMaxMs))
        }
      })()
      return () => {
        stopped = true
        abort.abort()
        wake?.()
        void handle?.close()
      }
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
    async commentIssue(issueId, owner, body) {
      const { issues } = await connected()
      await issues.comment({ owner, issue: issueId, body })
    },
  }
}
