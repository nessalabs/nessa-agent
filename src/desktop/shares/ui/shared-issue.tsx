import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { OwnerMark, useTeamRead } from "../../teams"
import { accessLabels, reachingShare, subjectName, type Share } from "../model/shares"
import { AccessEnded, lostAccess, useEnded } from "./shared-chat"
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
  const share = reach ?? opened
  const { ended, refuse } = useEnded(received.kind !== "read" || reach !== undefined)
  const owner = share?.owner
  const [read, reread] = useTeamRead(
    gateway && owner ? () => gateway.readIssue(issueId, owner) : undefined,
    `${issueId} ${owner?.kind}:${owner?.id}`,
  )
  const [text, setText] = useState("")
  const [sending, setSending] = useState(false)
  const [why, setWhy] = useState<string | null>(null)
  if (ended || (read.kind === "failed" && lostAccess(read.error) && !reach))
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!gateway || !owner) return null
  const ownerName = subjectName(owner, known)
  const access = share?.access
  const issue = read.kind === "read" ? read.value.issue : undefined
  const comment = () => {
    const body = text.trim()
    if (body === "") return
    setSending(true)
    setWhy(null)
    gateway.commentIssue(issueId, owner, body).then(
      () => {
        setText("")
        setSending(false)
        reread()
      },
      (error: unknown) => {
        setSending(false)
        if (lostAccess(error)) refuse()
        else setWhy("That didn't go through. Try again.")
      },
    )
  }
  return (
    <div className="shared-chat" data-shared-issue={issueId} data-access={access}>
      <div className="shared-chat-scroll">
        <header className="shared-chat-head">
          <h1 className="shared-title">
            {issue ? `#${issue.number} ${issue.title}` : (share?.title ?? "Shared issue")}
          </h1>
          <p className="shared-subline">
            <OwnerMark owner={owner} name={ownerName} />
            <span>
              {ownerName}’s issue{access ? ` · ${accessLabels[access]}` : ""}
            </span>
          </p>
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
        {read.kind === "read" ? (
          <ol className="shared-entries" aria-label="Timeline">
            {read.value.entries
              .filter((entry) => entry.kind === "comment" && entry.body)
              .map((entry) => (
                <li key={entry.entryId} className="shared-entry" data-issue-entry>
                  <span className="shared-entry-author">
                    {entry.author.kind === "person"
                      ? subjectName({ kind: "person", id: entry.author.id }, known)
                      : entry.author.id}
                  </span>{" "}
                  <span>{entry.body}</span>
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
          <form
            className="shared-comment"
            onSubmit={(event) => {
              event.preventDefault()
              comment()
            }}
          >
            <textarea
              className="shared-comment-field"
              aria-label="Comment"
              placeholder="Comment…"
              rows={2}
              value={text}
              disabled={sending}
              onChange={(event) => setText(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                  event.preventDefault()
                  comment()
                }
              }}
            />
            <div className="shared-comment-foot">
              <span className="shared-hint" role="status">
                {why ?? `${ownerName} and the issue’s agents see comments`}
              </span>
              <Button
                type="submit"
                variant="inverse"
                size="30"
                disabled={sending || text.trim() === ""}
              >
                Comment
              </Button>
            </div>
          </form>
        )}
      </div>
    </div>
  )
}
