import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import type { NessaCloudProvider, NessaCloudStatus } from "@nessa/client/internal"
import {
  NESSA_CLOUD_PROVIDERS,
  nessaCloudSignInElsewhere,
  providerShortLabel,
  type NessaCloudProblem,
} from "../adapters/nessa-cloud-gateway"
import { ErrorCode } from "../../cloud"
import "./nessa-cloud-row.css"
import { DialogAlert } from "../../ui/dialog-alert"

function ProviderGlyph({ provider }: { provider: NessaCloudProvider }) {
  switch (provider) {
    case "google":
      return (
        <svg viewBox="0 0 18 18" fill="none" aria-hidden="true">
          <path
            d="M17.17 9.2c0-.62-.06-1.22-.16-1.8H9v3.4h4.58a3.92 3.92 0 0 1-1.7 2.58v2.14h2.75c1.61-1.48 2.54-3.67 2.54-6.32Z"
            fill="#4285F4"
          />
          <path
            d="M9 17.5c2.3 0 4.23-.76 5.64-2.06l-2.75-2.14c-.76.51-1.74.82-2.89.82-2.22 0-4.1-1.5-4.78-3.52H1.38v2.2A8.5 8.5 0 0 0 9 17.5Z"
            fill="#34A853"
          />
          <path
            d="M4.22 10.6a5.1 5.1 0 0 1 0-3.2V5.2H1.38a8.5 8.5 0 0 0 0 7.6l2.84-2.2Z"
            fill="#FBBC05"
          />
          <path
            d="M9 3.88c1.25 0 2.37.43 3.26 1.27l2.44-2.44A8.17 8.17 0 0 0 9 .5 8.5 8.5 0 0 0 1.38 5.2l2.84 2.2C4.9 5.38 6.78 3.88 9 3.88Z"
            fill="#EA4335"
          />
        </svg>
      )
    case "apple":
      return (
        <svg viewBox="0 0 18 18" fill="currentColor" aria-hidden="true">
          <path d="M12.92 9.54c-.02-1.84 1.5-2.73 1.57-2.78-.86-1.25-2.19-1.42-2.66-1.44-1.13-.12-2.21.67-2.79.67-.58 0-1.46-.65-2.41-.63-1.24.02-2.38.72-3.02 1.83-1.29 2.24-.33 5.55.92 7.37.62.89 1.35 1.88 2.31 1.84.93-.04 1.28-.6 2.4-.6 1.12 0 1.44.6 2.42.58 1-.02 1.63-.9 2.24-1.79.71-1.03 1-2.03 1.02-2.08-.02-.01-1.98-.76-2-2.97Zm-1.84-5.43c.51-.62.86-1.48.76-2.34-.74.03-1.64.49-2.17 1.11-.47.55-.89 1.43-.78 2.27.83.06 1.68-.42 2.19-1.04Z" />
        </svg>
      )
    case "github":
      return (
        <svg viewBox="0 0 18 18" fill="currentColor" aria-hidden="true">
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M9 1a8 8 0 0 0-2.53 15.59c.4.07.55-.17.55-.38l-.01-1.36c-2.23.49-2.7-1.07-2.7-1.07-.36-.92-.89-1.17-.89-1.17-.73-.5.06-.49.06-.49.8.06 1.23.83 1.23.83.71 1.22 1.87.87 2.33.66.07-.52.28-.87.5-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.65 7.65 0 0 1 4 0c1.53-1.03 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48l-.01 2.2c0 .21.15.46.55.38A8 8 0 0 0 9 1Z"
          />
        </svg>
      )
    case "email":
      return (
        <svg
          viewBox="0 0 18 18"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <rect x="2.25" y="3.75" width="13.5" height="10.5" rx="2.25" />
          <path d="m3 5.25 6 4.5 6-4.5" />
        </svg>
      )
  }
}

function waitingTitle({
  url,
  provider,
}: NonNullable<NessaCloudStatus["signIn"]>): string {
  if (url === undefined) return nessaCloudSignInElsewhere
  return provider
    ? `Finish signing in with ${providerShortLabel(provider)}`
    : "Finish signing in in your browser"
}

export function NessaCloudSignInDialog({
  open,
  status,
  busy,
  error,
  onOpenChange,
  onChooseProvider,
  onReopenBrowser,
  onCancelSignIn,
}: {
  open: boolean
  status: NessaCloudStatus | undefined
  busy: boolean
  error: NessaCloudProblem
  onOpenChange: (open: boolean) => void
  onChooseProvider: (provider: NessaCloudProvider) => Promise<void>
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
            <p className="nessa-cloud-waiting-title">{waitingTitle(waiting)}</p>
            <p className="nessa-cloud-waiting-copy">
              {waiting.url === undefined
                ? "It ends in the browser where it began. Choosing another method cancels it."
                : "Finish signing in in your browser. Nessa connects when you’re done."}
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
                data-nessa-cloud="switch-method"
                onClick={() => {
                  void onCancelSignIn()
                }}
              >
                Choose another method
              </Button>
            </div>
          </div>
        ) : (
          <div className="nessa-cloud-providers" data-nessa-cloud="providers">
            {NESSA_CLOUD_PROVIDERS.map((option) => (
              <button
                key={option.id}
                type="button"
                className="nessa-cloud-provider-btn"
                disabled={busy}
                data-nessa-cloud-provider={option.id}
                onClick={() => {
                  void onChooseProvider(option.id)
                }}
              >
                <span className="nessa-cloud-provider-icon">
                  <ProviderGlyph provider={option.id} />
                </span>
                <span>{option.label}</span>
                <span className="nessa-cloud-provider-arrow" aria-hidden="true">
                  ↗
                </span>
              </button>
            ))}
          </div>
        )}

        <p className="nessa-cloud-note">
          Webhooks and relay stay sealed to this Mac&apos;s keys.
        </p>
      </div>
    </Dialog>
  )
}
