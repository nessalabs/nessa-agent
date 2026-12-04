import { useEffect, useMemo, useState } from "react"
import type { IssueEntry } from "@nessa/client"
import { OwnerMark, useTeamRead } from "../../teams"
import {
  accessLabels,
  joinedPages,
  reachingShare,
  subjectName,
  type Share,
} from "../model/shares"
import { lostAccess } from "../adapters/shares-gateway"
import { AccessEnded, useEnded, useLastShare } from "./shared-chat"
import { ShareeComposer } from "./sharee-composer"
import { useReceivedShares, useShareCandidates, useSharesGateway } from "./shares-context"
import "./shares.css"

/**
 * An issue someone shared with the person: its title, description and
 * timeline as the gateway lets them read it on its owner's board, and a
 * comment field when the share lets them comment. Every step is the
 * gateway's to admit; a refusal reads the shares again.
 */
export function SharedIssue({
  issueId,
  share: opened,
  onClose,
}: {
  issueId: string
  share: Share | undefined
  onClose: () => void
}) {
  const gateway = useSharesGateway()
  const { read: received } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const reach =
    received.kind === "read"
      ? reachingShare(received.value, { kind: "issue", id: issueId })
      : opened
  const share = useLastShare(reach ?? opened)
  const work = useMemo(() => ({ kind: "issue", id: issueId }) as const, [issueId])
  const { ended, refuse } = useEnded(work)
  const owner = share?.owner
  const [read, reread] = useTeamRead(
    gateway && owner ? () => gateway.readIssue(issueId, owner) : undefined,
    `${issueId} ${owner?.kind}:${owner?.id}`,
  )
  const refused =
    read.kind === "failed" && lostAccess(read.error) ? read.error : undefined
  // Read again whenever what is shared is: on focus and every half minute.
  // Not after a refusal: that read of the shares is the one deciding whether
  // access ended, and reading the issue again would only ask it again.
  const sharesRead = received.kind === "read" ? received.value : undefined
  const [readWith] = useState(sharesRead)
  useEffect(() => {
    if (sharesRead && sharesRead !== readWith && refused === undefined) reread()
    // Only a new read of the shares asks again, not a refusal settling.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sharesRead, readWith, reread])
  useEffect(() => {
    if (refused !== undefined) refuse()
  }, [refused, refuse])
  const [why, setWhy] = useState<string | null>(null)
  const [earlier, setEarlier] = useState<{
    readonly entries: readonly IssueEntry[]
    readonly more: boolean
    /** The entry the held pages end just before: the newest page's oldest when first read. */
    readonly boundary: string | undefined
  }>({ entries: [], more: false, boundary: undefined })
  const [reading, setReading] = useState(false)
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!gateway || !owner) return null
  const ownerName = subjectName(owner, known)
  const access = share?.access
  const issue = read.kind === "read" ? read.value.issue : undefined
  // Earlier pages stay while the newest page is read again, as long as it
  // still holds the entry they end just before: nothing falls between.
  const newest = read.kind === "read" ? read.value.entries : []
  const { joined, entries } = joinedPages(earlier, newest)
  const held = joined ? earlier.entries : []
  const more =
    joined && held.length > 0
      ? earlier.more
      : read.kind === "read" && read.value.moreEntries
  const showEarlier = async () => {
    const before = entries[0]?.entryId
    if (!before || reading || read.kind !== "read") return
    const boundary = held.length > 0 ? earlier.boundary : newest[0]?.entryId
    setReading(true)
    try {
      const answer = await gateway.readIssue(issueId, owner, before)
      setEarlier({
        entries: [...answer.entries, ...held],
        more: answer.moreEntries,
        boundary,
      })
    } catch (error) {
      if (lostAccess(error)) refuse()
      setWhy("Earlier comments couldn’t be read. Try again.")
    } finally {
      setReading(false)
    }
  }
  const comment = (body: string) => {
    setWhy(null)
    return gateway.commentIssue(issueId, owner, body).then(reread, (error: unknown) => {
      if (lostAccess(error)) {
        refuse()
        setWhy("That was refused. Checking what you can still do here.")
      } else setWhy("That didn't go through. Try again.")
      throw error
    })
  }
  return (
    <div className="shared-chat" data-shared-issue={issueId} data-access={access}>
      <div className="shared-chat-scroll">
        <header className="shared-chat-head">
          <h1 className="shared-title">
            {issue ? `#${issue.number} ${issue.title}` : (share?.title ?? "Shared issue")}
          </h1>
          <div className="shared-subline">
            <OwnerMark owner={owner} name={ownerName} />
            <span>
              {ownerName}’s issue{access ? ` · ${accessLabels[access]}` : ""}
            </span>
          </div>
        </header>
        {read.kind === "failed" ? (
          <p className="shared-empty">
            This issue couldn’t be read.{" "}
            <button type="button" className="teams-text-button" onClick={read.retry}>
              Try again
            </button>
          </p>
        ) : null}
        {issue?.description ? (
          <p className="shared-issue-text">{issue.description}</p>
        ) : null}
        {more ? (
          <button
            type="button"
            className="teams-text-button"
            data-shared-earlier
            disabled={reading}
            onClick={() => void showEarlier()}
          >
            Show earlier
          </button>
        ) : null}
        {read.kind === "read" ? (
          <ol className="shared-entries" aria-label="Timeline">
            {entries
              .filter((entry) => entry.kind === "comment" && entry.body)
              .map((entry) => (
                <li key={entry.entryId} className="shared-entry" data-issue-entry>
                  <span className="shared-entry-author">
                    {entry.author.kind === "person"
                      ? subjectName({ kind: "person", id: entry.author.id }, known)
                      : entry.author.id}
                  </span>{" "}
                  {entry.bodyCut ? (
                    <WholeComment
                      preview={entry.body ?? ""}
                      read={() => gateway.readComment(issueId, owner, entry.entryId)}
                    />
                  ) : (
                    <span>{entry.body}</span>
                  )}
                </li>
              ))}
          </ol>
        ) : null}
      </div>
      <div className="shared-chat-foot">
        {access === "read" || access === undefined ? (
          <p className="shared-read-only" data-shared-read-only>
            Read only
          </p>
        ) : (
          <ShareeComposer
            placeholder="Comment…"
            hint={why ?? `${ownerName} and the issue’s agents see comments`}
            onSend={comment}
          />
        )}
      </div>
    </div>
  )
}

/**
 * A comment the timeline read cut short: its preview, marked as cut, and a
 * way to read the rest.
 */
function WholeComment({
  preview,
  read,
}: {
  preview: string
  read: () => Promise<string>
}) {
  const [whole, setWhole] = useState<
    | { state: "cut" }
    | { state: "reading" }
    | { state: "read"; text: string }
    | { state: "failed" }
  >({ state: "cut" })
  if (whole.state === "read") return <span>{whole.text}</span>
  const readRest = async () => {
    if (whole.state === "reading") return
    setWhole({ state: "reading" })
    try {
      setWhole({ state: "read", text: await read() })
    } catch {
      setWhole({ state: "failed" })
    }
  }
  return (
    <>
      <span>{preview}…</span>{" "}
      {whole.state === "failed" ? <span>The rest couldn’t be read. </span> : null}
      <button
        type="button"
        className="teams-text-button"
        data-shared-whole-comment
        disabled={whole.state === "reading"}
        onClick={() => void readRest()}
      >
        {whole.state === "reading" ? "Reading…" : "Show the rest"}
      </button>
    </>
  )
}
