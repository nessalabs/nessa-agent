import { useCallback, useEffect, useRef } from "react"
import { IssueDetail } from "../../issues/ui/issue-detail"
import { useFollowProject, useIssues } from "../../issues/ui/issues-context"
import { sharedBoard } from "../../issues/model/board-key"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { lostAccess } from "../adapters/shares-gateway"
import { subjectName, type Share } from "../model/shares"
import { AccessEnded, useSharedViewer } from "./shared-access"
import { useReceivedShares, useShareCandidates } from "./shares-context"

/**
 * An issue someone shared with the person, opened in the one issue view on
 * its owner's board (`sharedBoard`), at the access the newest share gives.
 * A refusal reads the shares again; every new read of them reads the issue
 * again, since this board has no feed of its own.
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
  const work = { kind: "issue", id: issueId } as const
  const { share, viewer, ended, refuse } = useSharedViewer(work, opened)
  const { read: received } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const issues = useIssues()
  const owner = share?.owner
  const board = owner && !ended ? sharedBoard(owner, LOCAL_GATEWAY_ID) : null
  const refused = useCallback(
    (_issueId: string, error: unknown) => {
      if (lostAccess(error)) refuse()
    },
    [refuse],
  )
  useFollowProject(board, refused)
  const sharesRead = received.kind === "read" ? received.value : undefined
  const sharesSeen = useRef(sharesRead)
  useEffect(() => {
    if (sharesRead === sharesSeen.current) return
    sharesSeen.current = sharesRead
    if (board) issues.refresh(board)
  }, [sharesRead, board, issues])
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!board || !owner || !viewer) return null
  const ownerName = subjectName(owner, known)
  return (
    <div className="shared-chat-scroll" data-shared-issue={issueId} data-access={viewer}>
      <IssueDetail
        project={board}
        issueId={issueId}
        variant="page"
        viewer={viewer}
        whose={`${ownerName}’s issue`}
        nameOf={(personId) => subjectName({ kind: "person", id: personId }, known)}
        onRefused={(error) => {
          if (lostAccess(error)) refuse()
        }}
        onOpenThread={() => undefined}
        onOpenIssue={() => undefined}
      />
    </div>
  )
}
