import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { NessaRpcError, type ConversationView } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { OwnerMark, useTeamRead } from "../../teams"
import { useClock } from "../../../clock"
import { ReadOnlyTranscript, transcriptFrom } from "../../workspace"
import {
  accessLabels,
  dayLabel,
  reachingShare,
  subjectName,
  type Share,
} from "../model/shares"
import { ShareeComposer } from "./sharee-composer"
import { useReceivedShares, useShareCandidates, useSharesGateway } from "./shares-context"
import "./shares.css"

/** A refusal that means the person no longer reaches the work. */
export function lostAccess(error: unknown): boolean {
  for (let each: unknown = error; each instanceof Error; each = each.cause)
    if (each instanceof NessaRpcError) return lostCodes.has(each.code)
  return false
}

const lostCodes = new Set([
  "forbidden",
  "conversation_not_found",
  "conversation_deleted",
  "issue_not_found",
  "project_not_found",
])

/**
 * Whether the view says the person's access ended
 * (`docs/state/services/desktop/workspace/shared-with-you.md`): only after a
 * step of theirs was refused, and only once a newer read of what is shared
 * with them no longer lists a share reaching the work. A refusal alone may be
 * a share lowered under them, which reading again shows as such.
 */
export function useEnded(reaches: boolean) {
  const { reread } = useReceivedShares()
  const [refused, setRefused] = useState(false)
  const refuse = useCallback(() => {
    setRefused(true)
    reread()
  }, [reread])
  return { ended: refused && !reaches, refuse }
}

/**
 * The share the view last held: once the share ends, a newer read no longer
 * lists it, and the ended page still names the work and when it ended.
 */
export function useLastShare(share: Share | undefined): Share | undefined {
  const [last, setLast] = useState(share)
  if (share && share !== last) setLast(share)
  return share ?? last
}

/** The page a share's end leaves: what ended, and Close. */
export function AccessEnded({
  title,
  endsAtMs,
  onClose,
}: {
  title: string | undefined
  endsAtMs: number | undefined
  onClose: () => void
}) {
  const what = title ?? "this"
  return (
    <div className="shared-ended" data-shared-ended role="status">
      <p>
        {endsAtMs === undefined
          ? `Your access to ${what} ended`
          : `Your access to ${what} ended ${dayLabel(endsAtMs)}`}
      </p>
      <Button variant="tinted" size="30" onClick={onClose}>
        Close
      </Button>
    </div>
  )
}

/**
 * A chat someone shared with the person, in their window: read and followed
 * as the gateway lets them see it, with what the newest share lets them do
 * below it. Can read shows Read only; Can comment, a comment field whose
 * notes the owner sees and the agent is never handed; Can use, the composer.
 * The gateway admits every step itself; a refusal reads the shares again.
 */
export function SharedChat({
  conversationId,
  share: opened,
  onClose,
}: {
  conversationId: string
  share: Share | undefined
  onClose: () => void
}) {
  const gateway = useSharesGateway()
  const clock = useClock()
  const { read: received } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const reach =
    received.kind === "read"
      ? reachingShare(received.value, { kind: "conversation", id: conversationId })
      : opened
  const share = useLastShare(reach ?? opened)
  const { ended, refuse } = useEnded(received.kind !== "read" || reach !== undefined)
  const [changes, setChanges] = useState(0)
  const [view, rereadView] = useTeamRead(
    gateway ? () => gateway.readChat(conversationId) : undefined,
    `${conversationId}`,
  )
  const arrived = useRef(new Map<string, number>())
  const reads = useRef(0)
  useEffect(() => {
    if (!gateway) return
    return gateway.followChat(
      conversationId,
      () => setChanges((count) => count + 1),
      (error) => {
        if (lostAccess(error)) refuse()
      },
    )
  }, [gateway, conversationId, refuse])
  useEffect(() => {
    if (changes > 0) rereadView()
  }, [changes, rereadView])
  useEffect(() => {
    if (view.kind === "failed" && lostAccess(view.error)) refuse()
  }, [view, refuse])
  const transcript = useMemo(() => {
    if (view.kind !== "read") return undefined
    const chat: ConversationView = view.value
    const at = clock()
    reads.current += 1
    return transcriptFrom(
      chat,
      reads.current,
      (id) => {
        const seen = arrived.current.get(id)
        if (seen !== undefined) return seen
        arrived.current.set(id, at)
        return at
      },
      at,
    )
  }, [view, clock])
  const [why, setWhy] = useState<string | null>(null)
  if (ended || (view.kind === "failed" && lostAccess(view.error) && !reach))
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!gateway) return null
  const owner = share?.owner ? subjectName(share.owner, known) : "Someone"
  const access = share?.access
  const act = (step: Promise<void>) => {
    setWhy(null)
    return step.then(rereadView, (error: unknown) => {
      if (lostAccess(error)) refuse()
      else setWhy("That didn't go through. Try again.")
      throw error
    })
  }
  const title = view.kind === "read" ? (view.value.title ?? share?.title) : share?.title
  return (
    <div className="shared-chat" data-shared-chat={conversationId} data-access={access}>
      <div className="shared-chat-scroll">
        <header className="shared-chat-head">
          <h1 className="shared-title">{title ?? "Shared chat"}</h1>
          <div className="shared-subline">
            {share?.owner ? <OwnerMark owner={share.owner} name={owner} /> : null}
            <span>
              {owner}’s chat{access ? ` · ${accessLabels[access]}` : ""}
            </span>
          </div>
        </header>
        {transcript ? (
          <ReadOnlyTranscript
            messages={transcript.messages}
            activity={transcript.activity}
          />
        ) : view.kind === "failed" ? (
          <p className="shared-empty">
            This chat couldn’t be read.{" "}
            <button type="button" className="teams-text-button" onClick={view.retry}>
              Try again
            </button>
          </p>
        ) : null}
      </div>
      <div className="shared-chat-foot">
        {access === "read" || access === undefined ? (
          <p className="shared-read-only" data-shared-read-only>
            Read only
          </p>
        ) : (
          <>
            <ShareeComposer
              placeholder={access === "comment" ? "Comment…" : "Reply…"}
              hint={
                why ??
                (access === "comment"
                  ? `${owner} sees comments; the agent doesn’t act on them`
                  : `You’re using ${owner}’s chat`)
              }
              onSend={(message) =>
                act(
                  access === "comment"
                    ? gateway.comment(conversationId, message)
                    : gateway.send(conversationId, message),
                )
              }
            />
          </>
        )}
      </div>
    </div>
  )
}
