import { Button } from "@nessa-ui/react/button"
import type { NessaCloudStatus } from "@nessa/client/internal"
import {
  nessaCloudSignInElsewhere,
  type NessaCloudProblem,
} from "../adapters/nessa-cloud-gateway"
import { ErrorCode } from "../../cloud"
import "./nessa-cloud-row.css"
import { setting } from "../model/settings-catalogue"
import { ServiceDialog } from "./connect-dialog"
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
    <ServiceDialog
      service="nessa-cloud"
      data-nessa-cloud="dialog"
      onClose={() => onOpenChange(false)}
      title={
        !waiting
          ? "Sign in to Nessa Cloud"
          : waiting.url === undefined
            ? nessaCloudSignInElsewhere
            : "Finish in your browser"
      }
      description={
        !waiting
          ? setting("nessa-cloud").detail
          : waiting.url === undefined
            ? "It ends in the browser where it began. Cancel it to sign in here."
            : "Nessa connects when you’re done."
      }
    >
      {error.text ? (
        <DialogAlert data-nessa-cloud="dialog-error">{error.text}</DialogAlert>
      ) : null}
      <ErrorCode runId={error.runId} />
      {waiting ? (
        <div className="service-dialog-actions" data-nessa-cloud="waiting">
          {waiting.url ? (
            <Button
              type="button"
              variant="secondary"
              size="lg"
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
            size="lg"
            disabled={busy}
            data-nessa-cloud="cancel-sign-in"
            onClick={() => {
              void onCancelSignIn()
            }}
          >
            Cancel sign-in
          </Button>
        </div>
      ) : (
        <div className="service-dialog-actions">
          <Button
            type="button"
            size="lg"
            disabled={busy}
            data-nessa-cloud="continue"
            onClick={() => {
              void onContinue()
            }}
          >
            Continue in browser
          </Button>
        </div>
      )}
    </ServiceDialog>
  )
}
