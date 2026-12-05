import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import type { Viewer } from "../../workspace/model/viewer"
import { dayLabel, reachingShare, type Share, type SharedWork } from "../model/shares"
import { useReceivedShares } from "./shares-context"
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
 * Who views shared work in the one chat or issue view, and the share behind
 * it: the most a share in force gives by the newest read (or the share the
 * view was opened with, before any read), and whether access ended. The
 * viewer is the held share's access, so a read cut short that leaves the
 * work out keeps both, until a whole read ends it.
 */
export function useSharedViewer(work: SharedWork, opened: Share | undefined) {
  const { read: received } = useReceivedShares()
  const reach = received.kind === "read" ? reachingShare(received.value, work) : opened
  const share = useLastShare(reach ?? opened)
  const { ended, refuse } = useEnded(work)
  const viewer: Viewer | undefined = share?.access
  return { share, viewer, ended, refuse }
}
