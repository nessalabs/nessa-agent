import { useState } from "react"
import { ReadFailure } from "../../teams"
import type { SharedWork, ShareSubject } from "../model/shares"
import { subjectKey } from "../model/shares"
import { shareRefusalText } from "../model/share-refusal"
import { ShareDialog } from "./share-dialog"
import { ShareRow, type RowChange } from "./share-row"
import {
  useFreshShareCandidates,
  useSharesGateway,
  useWorkShares,
} from "./shares-context"
import "./shares.css"

/**
 * A project's Access page › Shared with: who else the project is shared with,
 * each row changeable in place, and Share… to share it with someone new.
 * Every row is the gateway's last answer; a change names the revision it
 * read and the list is read again after it, landed or refused.
 */
export function SharedWithSection({
  work,
  workName,
}: {
  work: SharedWork
  workName: string
}) {
  const gateway = useSharesGateway()
  const candidates = useFreshShareCandidates()
  const [read, reread] = useWorkShares(gateway, work.kind, work.id)
  const [sharing, setSharing] = useState(false)
  const [changing, setChanging] = useState<string | null>(null)
  const [why, setWhy] = useState<string | null>(null)
  if (!gateway) return null
  const known = candidates.kind === "read" ? candidates.value : undefined
  const change = (subject: ShareSubject, revision: number, next: RowChange) => {
    setChanging(subjectKey(subject))
    setWhy(null)
    gateway
      .change({
        work,
        subject,
        access: next.access,
        ...(next.access !== null && next.endsAtMs !== undefined
          ? { endsAtMs: next.endsAtMs }
          : {}),
        expectedRevision: revision,
      })
      .catch((error: unknown) => setWhy(shareRefusalText(error)))
      .finally(() => {
        setChanging(null)
        reread()
      })
  }
  return (
    <div className="teams-section" data-shared-with={`${work.kind}:${work.id}`}>
      <div className="teams-section-head">
        <h3>Shared with</h3>
        <button
          type="button"
          className="teams-text-button"
          data-share-open
          onClick={() => setSharing(true)}
        >
          Share…
        </button>
      </div>
      <div className="teams-card" data-flat>
        {read.kind === "failed" ? (
          <ReadFailure text="Who it’s shared with couldn’t be read." retry={read.retry} />
        ) : read.kind === "reading" ? null : read.value.shares.length === 0 ? (
          <p className="teams-empty">No one else</p>
        ) : (
          read.value.shares.map((share) => (
            <ShareRow
              key={subjectKey(share.subject)}
              share={share}
              candidates={known}
              busy={changing === subjectKey(share.subject)}
              onChange={(next) => change(share.subject, share.revision, next)}
            />
          ))
        )}
      </div>
      <p className="teams-refusal" role="status">
        {why}
      </p>
      {sharing ? (
        <ShareDialog
          gateway={gateway}
          work={work}
          workName={workName}
          listShares={false}
          onDone={() => {
            setSharing(false)
            reread()
          }}
        />
      ) : null}
    </div>
  )
}

export default SharedWithSection
