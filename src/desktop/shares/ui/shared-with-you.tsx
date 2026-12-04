import { OwnerMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import { useSidebarView } from "../../workspace"
import { accessLabels, receivedWork, subjectName, type Share } from "../model/shares"
import { SharedChat } from "./shared-chat"
import { SharedIssue } from "./shared-issue"
import { useReceivedShares, useShareCandidates } from "./shares-context"
import "./shares.css"

/** Shared with you's page: the list, or the shared chat or issue open in it. */
export function SharedWithYouPage() {
  const sidebar = useSidebarView()
  const { read } = useReceivedShares()
  const open = sidebar?.state.shared ?? null
  const shares = read.kind === "read" ? read.value : undefined
  const close = () => sidebar?.dispatch({ type: "showShared", chat: null })
  if (open !== null) {
    const [kind, id] = splitOpen(open)
    const share = shares?.shares.find(
      (each) => each.work.kind === kind && each.work.id === id,
    )
    return kind === "issue" ? (
      <SharedIssue issueId={id} share={share} onClose={close} />
    ) : (
      <SharedChat conversationId={id} share={share} onClose={close} />
    )
  }
  return (
    <SharedList onOpen={(key) => sidebar?.dispatch({ type: "showShared", chat: key })} />
  )
}

/** What the page has open: `conversation:<id>` or `issue:<id>`. */
export function openKey(kind: "conversation" | "issue", id: string): string {
  return `${kind}:${id}`
}

function splitOpen(key: string): ["conversation" | "issue", string] {
  const at = key.indexOf(":")
  const kind = key.slice(0, at)
  return [kind === "issue" ? "issue" : "conversation", key.slice(at + 1)]
}

function SharedList({ onOpen }: { onOpen: (key: string) => void }) {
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
  onOpen: (key: string) => void
}) {
  const target =
    share.work.kind === "conversation"
      ? openKey("conversation", share.work.id)
      : share.work.kind === "issue"
        ? openKey("issue", share.work.id)
        : share.lead
          ? openKey("conversation", share.lead)
          : undefined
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
