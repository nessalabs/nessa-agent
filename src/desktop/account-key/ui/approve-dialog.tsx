import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ErrorCode, type KeyRequest } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import type { AnswerView } from "../model/approving"
import { RestedButton } from "./rested-button"
import { SharedNumber } from "./shared-number"
import "./account-key.css"

export default function ApproveDialog({
  request: { requestId, name, number },
  view: { alert, runId, offers, busy: answering, doing },
  opening,
  onApprove,
  onTurnAway,
  onRetry,
  onReadAgain,
  onClose,
}: {
  request: KeyRequest
  view: AnswerView
  opening: boolean
  onApprove: () => void
  onTurnAway: () => void
  onRetry: () => void
  onReadAgain: () => void
  onClose: () => void
}) {
  const busy = opening || answering
  return (
    <Dialog
      open
      size="sm"
      title={`Approve ${name}?`}
      description="It will be able to open your vault and synced artifacts. Check that it shows the same number."
      data-account-key-approve={requestId}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={
        offers === "close" ? (
          <Button onClick={onClose}>Close</Button>
        ) : offers !== "answers" ? (
          <Button
            disabled={busy}
            onClick={offers === "read_again" ? onReadAgain : onRetry}
          >
            Try again
          </Button>
        ) : (
          <>
            <RestedButton variant="outline" disabled={busy} onClick={onTurnAway}>
              {doing === "turn_away" ? "Turning away…" : "Not me"}
            </RestedButton>
            <RestedButton disabled={busy} onClick={onApprove}>
              {doing === "approve" ? "Approving…" : "Approve"}
            </RestedButton>
          </>
        )
      }
    >
      <div className="account-key-dialog">
        <SharedNumber number={number} />
        {alert ? <DialogAlert>{alert}</DialogAlert> : null}
        <ErrorCode runId={runId} />
      </div>
    </Dialog>
  )
}
