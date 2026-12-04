import { OwnerMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import { hereId, useSidebarView, useWorkspaceDispatch } from "../../workspace"
import { openSession } from "../../workspace/adapters/store/commands"
import { accessLabels, receivedWork, subjectName, type Share } from "../model/shares"
import { SharedIssue } from "./shared-issue"
import { useReceivedShares, useShareCandidates } from "./shares-context"
import "./shares.css"

/**
 * Shared with you's page: the list, or a shared issue open in it. A shared
 * chat opens in the workspace's own chat view, as the person's chats do.
 */
export function SharedWithYouPage() {
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const { read } = useReceivedShares()
  const issueId = sidebar?.state.shared ?? null
  const shares = read.kind === "read" ? read.value : undefined
  const close = () => sidebar?.dispatch({ type: "showShared", issue: null })
  if (issueId !== null) {
    const share = shares?.shares.find(
      (each) => each.work.kind === "issue" && each.work.id === issueId,
    )
    return <SharedIssue issueId={issueId} share={share} onClose={close} />
  }
  return (
    <SharedList
      onOpen={(target) => {
        if (target.kind === "issue")
          sidebar?.dispatch({ type: "showShared", issue: target.id })
        else {
          dispatch(openSession({ sessionId: hereId(target.id) }))
          sidebar?.dispatch({ type: "workspaceMoved" })
        }
      }}
    />
  )
}

/** What a row opens: a shared chat (or a shared project's lead chat), or a shared issue. */
interface OpenTarget {
  readonly kind: "conversation" | "issue"
  readonly id: string
}

function SharedList({ onOpen }: { onOpen: (target: OpenTarget) => void }) {
  const { read, showMore } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const rows = read.kind === "read" ? receivedWork(read.value) : []
  const more = read.kind === "read" && read.value.more === true
  return (
    <div className="shared-page" data-shared-with-you>
      <h1 className="shared-title">Shared with you</h1>
      {read.kind === "read" && rows.length === 0 && !more ? (
        <p className="shared-empty">Nothing is shared with you now.</p>
      ) : null}
      <ul role="list" className="shared-list">
        {rows.map((share) => (
          <li key={`${share.work.kind}:${share.work.id}`}>
            <SharedRow
              share={share}
              ownerName={ownerName(share, known)}
              onOpen={onOpen}
            />
          </li>
        ))}
      </ul>
      {more ? (
        <button
          type="button"
          className="teams-text-button shared-more"
          data-shared-more
          onClick={showMore}
        >
          Show more
        </button>
      ) : null}
    </div>
  )
}

function ownerName(share: Share, known: Parameters<typeof subjectName>[1]): string {
  return share.owner ? subjectName(share.owner, known) : "Someone"
}

function SharedRow({
  share,
  ownerName: owner,
  onOpen,
}: {
  share: Share
  ownerName: string
  onOpen: (target: OpenTarget) => void
}) {
  const target: OpenTarget | undefined =
    share.work.kind === "channel"
      ? share.lead
        ? { kind: "conversation", id: share.lead }
        : undefined
      : { kind: share.work.kind, id: share.work.id }
  return (
    <button
      type="button"
      className="shared-row"
      data-shared-row={`${share.work.kind}:${share.work.id}`}
      disabled={target === undefined}
      onClick={() => {
        if (target) onOpen(target)
      }}
    >
      <span className="shared-row-icon" aria-hidden="true">
        {share.work.kind === "conversation" && share.owner ? (
          <OwnerMark owner={share.owner} name={owner} />
        ) : (
          <DesktopIcon name={share.work.kind === "issue" ? "tag" : "folder"} />
        )}
      </span>
      <span className="teams-row-text">
        <span className="teams-row-name">
          {share.title ??
            (share.work.kind === "issue" ? "Untitled issue" : "Untitled chat")}
        </span>
        <span className="teams-row-detail">
          {owner} · {accessLabels[share.access]}
        </span>
      </span>
    </button>
  )
}

export default SharedWithYouPage
