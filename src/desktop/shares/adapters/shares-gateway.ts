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
import { prepareSubmission } from "@nessa/client"
import {
  hasEnded,
  type Candidates,
  type Share,
  type ShareAccess,
  type SharedWork,
  type SharesRead,
  type ShareSubject,
} from "../model/shares"

/** What sharing asks of the window's gateway client. */
export interface SharesClient {
  readonly shares: ShareApi
  readonly conversation: Pick<ConversationApi, "read" | "submit"> &
    Partial<Pick<ConversationApi, "message">>
  readonly issues: Pick<IssueApi, "read" | "comment">
  subscribe(threadId: string): Promise<ThreadSubscription>
}

/** The most pages of `share.received` one read walks (32 shares each). */
const RECEIVED_PAGES = 8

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
  received(): Promise<SharesRead>
  candidates(): Promise<Candidates>
  change(change: ShareChange): Promise<void>
  /** The shared chat as the gateway reads it for this person now. */
  readChat(conversationId: string): Promise<ConversationView>
  /**
   * Hears each change to a shared chat until the returned stop is called;
   * `onEnd` hears the stream end (a refusal, or the connection went).
   */
  followChat(
    conversationId: string,
    onChange: () => void,
    onEnd: (error: unknown) => void,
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
  return {
    async list(work) {
      const { shares } = await connected()
      const read = await shares.list(work)
      return {
        shares: read.shares.map((view) => shareFrom(view, read.serverNowMs)),
        nowMs: read.serverNowMs,
      }
    },
    async received() {
      const { shares } = await connected()
      const all: Share[] = []
      let nowMs = 0
      let cursor: Parameters<ShareApi["received"]>[0]
      for (let page = 0; page < RECEIVED_PAGES; page += 1) {
        const read = await shares.received(cursor)
        nowMs = Math.max(nowMs, read.serverNowMs)
        all.push(...read.shares.map((view) => shareFrom(view, read.serverNowMs)))
        if (!read.next) break
        cursor = read.next
      }
      return { shares: all, nowMs }
    },
    async candidates() {
      const { shares } = await connected()
      const read = await shares.candidates()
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
    followChat(conversationId, onChange, onEnd) {
      let stopped = false
      let subscription: ThreadSubscription | undefined
      void (async () => {
        try {
          const client = await connected()
          subscription = await client.subscribe(conversationId)
          if (stopped) {
            await subscription.close()
            return
          }
          for await (const _batch of subscription) {
            if (stopped) return
            onChange()
          }
          if (!stopped) onEnd(undefined)
        } catch (error) {
          if (!stopped) onEnd(error)
        }
      })()
      return () => {
        stopped = true
        void subscription?.close()
      }
    },
    async comment(conversationId, text) {
      const { conversation } = await connected()
      if (!conversation.message) throw new Error("This gateway takes no comments")
      await conversation.message(conversationId, text, "record_only", {
        requestId: newId(),
      })
    },
    async send(conversationId, text) {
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
