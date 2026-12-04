import { useEffect, useMemo, useState } from "react"
import { lostAccess, type ChatSteps, type SharesGateway } from "../adapters/shares-gateway"
import { Button } from "@nessa-ui/react/button"
import { OwnerMark } from "../../teams"
import { hereId, ReadOnlyTranscript, type Transcript } from "../../workspace"
import {
  accessLabels,
  dayLabel,
  reachingShare,
  subjectName,
  type Share,
  type SharedWork,
} from "../model/shares"
import { ShareeComposer } from "./sharee-composer"
import { useReceivedShares, useShareCandidates, useSharesGateway } from "./shares-context"
import "./shares.css"

/**
 * Whether the view says the person's access ended
 * (`docs/state/services/desktop/workspace/shared-with-you.md`): only when a
 * read of what is shared with them, complete and newer than the view, lists
 * no share reaching the work. A refused step reads again at once; the
 * refusal alone may be a share lowered under them, which that read shows.
 */
export function useEnded(work: SharedWork) {
  const { read, reread, asked, askedAt } = useReceivedShares()
  const [opened] = useState(asked)
  const value = read.kind === "read" ? read.value : undefined
  const gone =
    value !== undefined &&
    askedAt(value) > opened &&
    !value.more &&
    reachingShare(value, work) === undefined
  return { ended: gone, refuse: reread }
}

/**
 * The steps the person takes in the chat they opened, kept for as long as
 * it stays open: a send whose answer was lost is retried by these steps
 * with its first identity, so they are state, never a cache.
 */
function useChatSteps(
  gateway: SharesGateway | undefined,
  conversationId: string,
): ChatSteps | undefined {
  const make = () => ({ gateway, conversationId, steps: gateway?.chatSteps(conversationId) })
  const [held, setHeld] = useState(make)
  if (held.gateway === gateway && held.conversationId === conversationId) return held.steps
  const next = make()
  setHeld(next)
  return next.steps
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
  const { read: received } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const reach =
    received.kind === "read"
      ? reachingShare(received.value, { kind: "conversation", id: conversationId })
      : opened
  const share = useLastShare(reach ?? opened)
  const work = useMemo(
    () => ({ kind: "conversation", id: conversationId }) as const,
    [conversationId],
  )
  const { ended, refuse } = useEnded(work)
  const [transcript, setTranscript] = useState<Transcript>()
  useEffect(() => {
    if (!gateway || ended) return
    return gateway.followChat(conversationId, { transcript: setTranscript, lost: refuse })
  }, [gateway, conversationId, ended, refuse])
  const steps = useChatSteps(gateway, conversationId)
  const [why, setWhy] = useState<string | null>(null)
  const [readingEarlier, setReadingEarlier] = useState(false)
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!gateway || !steps) return null
  const owner = share?.owner ? subjectName(share.owner, known) : "Someone"
  const access = share?.access
  const act = (step: Promise<void>) => {
    setWhy(null)
    return step.catch((error: unknown) => {
      if (lostAccess(error)) {
        refuse()
        setWhy("That was refused. Checking what you can still do here.")
      } else setWhy("That didn't go through. Try again.")
      throw error
    })
  }
  const title = share?.title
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
        {transcript?.history?.earlier ? (
          <button
            type="button"
            className="teams-text-button"
            data-shared-earlier
            disabled={readingEarlier}
            onClick={() => {
              setReadingEarlier(true)
              gateway
                .earlierChat(conversationId)
                .catch(() => setWhy("Earlier turns couldn’t be read. Try again."))
                .finally(() => setReadingEarlier(false))
            }}
          >
            Show earlier
          </button>
        ) : null}
        {transcript ? (
          <ReadOnlyTranscript
            sessionId={hereId(conversationId)}
            messages={transcript.messages}
            activity={transcript.activity}
          />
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
                    ? steps.comment(message)
                    : steps.send(message),
                )
              }
            />
          </>
        )}
      </div>
    </div>
  )
}
