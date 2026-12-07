import { useCallback, useEffect, useRef } from "react"
import { IssueDetail } from "../../issues/ui/issue-detail"
import { IssuePage, useIssueNumber } from "../../issues/ui/issue-page"
import { useFollowProject, useIssues } from "../../issues/ui/issues-context"
import { sharedBoard } from "../../issues/model/board-key"
import { lostAccess } from "../adapters/shares-gateway"
import type { Share } from "../model/shares"
import { AccessEnded, placeNames, SharedAway, useSharedViewer } from "./shared-access"
import { useShareCandidates } from "./shares-context"

/**
 * An issue someone shared with the person, opened in the one issue view on
 * its owner's board (`sharedBoard`), at the access the newest share gives.
 * This board has no feed of its own: every new read of the shares reads the
 * issue again, unless the issue was refused, which only a change to the
 * share reaching it reads again. A refusal reads the shares again. The
 * board and the shares are those of the gateway that shared it (`gatewayId`,
 * the window's own when absent).
 */
export function SharedIssue({
  issueId,
  gatewayId,
  share: opened,
  onOpenChat,
  onClose,
}: {
  issueId: string
  gatewayId?: string
  share: Share | undefined
  onOpenChat: (sessionId: string) => void
  onClose: () => void
}) {
  const work = { kind: "issue", id: issueId } as const
  const { share, viewer, ended, refuse, place } = useSharedViewer(work, opened, gatewayId)
  const received = place.read
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const issues = useIssues()
  const owner = share?.owner
  const board = owner && !ended ? sharedBoard(owner, place.gatewayId) : null
  const number = useIssueNumber(board, issueId)
  const refused = useCallback(
    (_issueId: string, error: unknown) => {
      if (lostAccess(error)) refuse()
    },
    [refuse],
  )
  useFollowProject(board, refused)
  const sharesRead = received.kind === "read" ? received.value : undefined
  const grant = share ? `${share.revision} ${viewer}` : undefined
  const seen = useRef({ sharesRead, grant })
  useEffect(() => {
    const was = seen.current
    if (sharesRead === was.sharesRead && grant === was.grant) return
    seen.current = { sharesRead, grant }
    if (!board) return
    if (grant !== was.grant) issues.refresh(board)
    else issues.reread(board)
  }, [sharesRead, grant, board, issues])
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!board || !owner || !viewer) return null
  const names = placeNames(place, owner, known)
  return (
    <div className="shared-issue" data-shared-issue={issueId} data-access={viewer}>
      <div className="issues-inset nessa-inset-panel">
        <IssuePage
          crumb="Shared with you"
          backLabel="Back to Shared with you"
          number={number}
          mark={place.away ? <SharedAway name={place.title} what="issue" /> : undefined}
          onBack={onClose}
        >
          <IssueDetail
            project={board}
            issueId={issueId}
            variant="page"
            viewer={viewer}
            whose={`${names.owner}’s issue`}
            nameOf={names.of}
            away={place.away}
            onRefused={(error) => {
              if (lostAccess(error)) refuse()
            }}
            onOpenThread={onOpenChat}
            onOpenIssue={() => undefined}
          />
        </IssuePage>
      </div>
    </div>
  )
}
