import { DiffCounts } from "@nessa-ui/react/diff-file"
import { DesktopIcon } from "../../../ui/icons"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { hasChanges } from "../../model/changes"
import { useChanges } from "./changes-source"

export function ChangesSection({ sessionId }: { sessionId: string }) {
  const changes = useChanges(sessionId, { readOnOpen: true })
  const dispatch = useWorkspaceDispatch()
  const listing = changes?.state.listing
  if (!changes || !hasChanges(changes.state) || listing?.state !== "ready") return null
  const name = listing.repository.branch ?? listing.repository.name
  return (
    <div className="chat-context-section" data-chat-context-section="changes">
      <div className="chat-context-body">
        <button
          type="button"
          className="chat-context-row chat-context-go"
          data-chat-context-open="changes"
          onClick={() => dispatch(openView({ kind: "changes", sessionId }))}
        >
          <DesktopIcon name="branch" size={16} aria-hidden="true" />
          <span
            className="chat-context-name"
            title={`${listing.repository.name} · ${name}`}
          >
            {name}
          </span>
          <DiffCounts
            className="chat-context-counts"
            additions={listing.totals.additions}
            deletions={listing.totals.deletions}
          />
          <DesktopIcon
            name="chevronRight"
            size={14}
            className="chat-context-chevron"
            aria-hidden="true"
          />
        </button>
      </div>
    </div>
  )
}
