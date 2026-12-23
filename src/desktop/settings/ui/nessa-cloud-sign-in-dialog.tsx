import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import type { NessaCloudStatus } from "@nessa/client"
import {
  nessaCloudSignInElsewhere,
  type NessaCloudProblem,
} from "../adapters/nessa-cloud-gateway"
import { ErrorCode } from "../../cloud"
import "./nessa-cloud-row.css"
import { DialogAlert } from "../../ui/dialog-alert"

export function NessaCloudSignInDialog({
  open,
  status,
  busy,
  error,
  onOpenChange,
  onContinue,
  onReopenBrowser,
  onCancelSignIn,
}: {
  open: boolean
  status: NessaCloudStatus | undefined
  busy: boolean
  error: NessaCloudProblem
  onOpenChange: (open: boolean) => void
  onContinue: () => Promise<void>
  onReopenBrowser: () => void
  onCancelSignIn: () => Promise<void>
}) {
  if (!open) return null

  const waiting = status?.signIn?.state === "waiting" ? status.signIn : undefined

  return (
    <Dialog
      open
      size="sm"
      data-nessa-cloud="dialog"
      onOpenChange={onOpenChange}
      title="Sign in to Nessa Cloud"
      description="Opens in your browser so passkeys and saved accounts work."
    >
      <div className="nessa-cloud-dialog">
        {error.text ? (
          <DialogAlert data-nessa-cloud="dialog-error">{error.text}</DialogAlert>
        ) : null}
        <ErrorCode runId={error.runId} />

        {waiting ? (
          <div className="nessa-cloud-waiting" data-nessa-cloud="waiting">
            <p className="nessa-cloud-waiting-title">
              {waiting.url === undefined
                ? nessaCloudSignInElsewhere
                : "Finish signing in in your browser"}
            </p>
            <p className="nessa-cloud-waiting-copy">
              {waiting.url === undefined
                ? "It ends in the browser where it began. Cancel it to sign in here."
                : "Nessa connects when you’re done."}
            </p>
            <div className="nessa-cloud-waiting-actions">
              {waiting.url ? (
                <Button
                  type="button"
                  variant="secondary"
                  size="28"
                  disabled={busy}
                  data-nessa-cloud="reopen"
                  onClick={onReopenBrowser}
                >
                  Open browser again
                </Button>
              ) : null}
              <Button
                type="button"
                variant={waiting.url ? "ghost" : "secondary"}
                size="28"
                disabled={busy}
                data-nessa-cloud="cancel-sign-in"
                onClick={() => {
                  void onCancelSignIn()
                }}
              >
                Cancel
              </Button>
            </div>
          </div>
        ) : (
          <Button
            type="button"
            size="30"
            disabled={busy}
            data-nessa-cloud="continue"
            onClick={() => {
              void onContinue()
            }}
          >
            Continue in browser
          </Button>
        )}

        <p className="nessa-cloud-note">
          Webhooks and relay stay sealed to this Mac&apos;s keys.
        </p>
      </div>
    </Dialog>
  )
}
