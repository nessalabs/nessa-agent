import { Fragment, useEffect, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { VaultRecoveryCodeDialog } from "../../../vault/settings"
import { ErrorCode, useCloudSources } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import {
  anyOf,
  newSession,
  openingView,
  sawStanding,
  type OpeningStep,
  type OpeningView,
} from "../model/opening"
import { onlyAbout, useAccountKey, type AccountKeyControls } from "./account-key"
import { CodeForm, formId } from "./code-form"
import { RestedButton } from "./rested-button"
import { SharedNumber } from "./shared-number"
import "./account-key.css"

const opensThings = [
  "ask_devices",
  "confirm",
  "stop_asking",
  "use_recovery_code",
  "start_over",
  "open_with_nessa",
] as const

export function OpenHereDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  return <OpenHere controls={useAccountKey(account)} onClose={onClose} />
}

export function OpenHere({
  controls,
  onClose,
}: {
  controls: AccountKeyControls
  onClose: () => void
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } = onlyAbout(
    controls,
    opensThings,
  )
  const id = useId()
  const { vaultHere } = useCloudSources()
  const [step, setStep] = useState<OpeningStep>("ask")
  const [typed, setTyped] = useState("")
  const [session, setSession] = useState(newSession)
  const seen = sawStanding(session, heard.value?.kind, change)
  if (seen !== session) setSession(seen)
  const view = openingView(heard, change, step, seen, vaultHere?.() ?? false)
  const done = view.kind === "done"
  useEffect(() => {
    if (done) onClose()
  }, [done, onClose])
  const startOver = () => {
    if (heard.value?.kind === "locked" || heard.value?.kind === "waiting")
      send({ kind: "start_over", version: heard.value.version, understood: true })
  }
  if (view.kind === "done") return null
  if (view.kind === "make_code")
    return (
      <VaultRecoveryCodeDialog
        onConfirmed={() => send(view.confirmed)}
        onCancel={dismiss}
      />
    )

  const asked = view.kind === "reading" || view.kind === "unread" ? undefined : view
  const busy = opening || asked?.busy === true
  const withNessa = change.kind !== "none" && change.change.kind === "open_with_nessa"
  const again = asked?.again !== undefined
  const shows = asked !== undefined && !["ask", "asking", "lost"].includes(asked.kind)
  const show = (next: OpeningStep) => {
    dismiss()
    setTyped("")
    setStep(next)
  }
  const stop = () => send({ kind: "stop_asking" })
  const useCode = (
    <Button variant="tinted" disabled={busy} onClick={() => show("code")}>
      Use recovery code
    </Button>
  )
  const actions = (): ReactNode => {
    if (view.kind === "reading") return null
    if (view.kind === "unread" || view.again)
      return (
        <Button
          disabled={opening}
          onClick={view.kind === "unread" || view.again === "read" ? readAgain : retry}
        >
          Try again
        </Button>
      )
    switch (view.kind) {
      case "ask":
        return (
          <>
            {useCode}
            <Button
              variant={view.nessaHelps ? "tinted" : undefined}
              disabled={busy}
              onClick={() => send({ kind: "ask_devices" })}
            >
              {busy && !withNessa ? "Asking…" : "Ask my devices"}
            </Button>
            {view.nessaHelps ? (
              <Button disabled={busy} onClick={() => send({ kind: "open_with_nessa" })}>
                {busy && withNessa ? "Opening…" : "Open with Nessa"}
              </Button>
            ) : null}
          </>
        )
      case "code":
        return (
          <>
            <Button variant="tinted" disabled={busy} onClick={() => show("lost")}>
              I lost it
            </Button>
            <Button variant="tinted" disabled={busy} onClick={() => show("ask")}>
              Back
            </Button>
            <Button
              type="submit"
              form={formId(id)}
              disabled={busy || typed.trim() === ""}
            >
              {busy ? "Checking…" : "Open"}
            </Button>
          </>
        )
      case "lost":
        return (
          <>
            <Button variant="tinted" disabled={busy} onClick={() => show("code")}>
              Back
            </Button>
            <RestedButton variant="destructive" disabled={busy} onClick={startOver}>
              {busy ? "Starting over…" : "Delete and start over"}
            </RestedButton>
          </>
        )
      case "compare":
        return (
          <>
            <RestedButton variant="tinted" disabled={busy} onClick={stop}>
              No, it’s different
            </RestedButton>
            <RestedButton
              disabled={busy}
              onClick={() =>
                send({
                  kind: "confirm",
                  requestId: view.requestId,
                  number: view.number,
                })
              }
            >
              Yes, it’s the same
            </RestedButton>
          </>
        )
      case "asking":
      case "approving":
        return (
          <>
            {useCode}
            <Button variant="tinted" disabled={busy} onClick={stop}>
              Stop asking
            </Button>
          </>
        )
    }
  }
  return (
    <Dialog
      open
      size="md"
      className={
        view.kind === "ask" && view.nessaHelps ? "account-key-three-ways" : undefined
      }
      title={titleOf(view)}
      description={aboutOpening(view)}
      data-account-key-opening={view.kind}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={<Fragment key={view.kind}>{actions()}</Fragment>}
    >
      {asked && (asked.alert || shows) ? (
        <div className="account-key-dialog">
          {asked.kind === "code" ? (
            <CodeForm
              id={id}
              value={typed}
              disabled={busy || again}
              onChange={setTyped}
              onSubmit={() => send({ kind: "use_recovery_code", code: typed })}
            />
          ) : null}
          {asked.kind === "compare" || asked.kind === "approving" ? (
            <SharedNumber number={asked.number} />
          ) : null}
          {asked.alert ? <DialogAlert>{asked.alert}</DialogAlert> : null}
          <ErrorCode runId={asked.runId} />
        </div>
      ) : view.kind === "unread" && view.runId ? (
        <div className="account-key-dialog">
          <ErrorCode runId={view.runId} />
        </div>
      ) : null}
    </Dialog>
  )
}

type ShownView = Exclude<OpeningView, { kind: "done" | "make_code" }>

function titleOf({ kind }: ShownView): string {
  if (kind === "compare") return "Do the numbers match?"
  return kind === "lost" ? "Start over?" : "Open your things on this computer"
}

function aboutOpening(view: ShownView): string {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "ask":
      if (view.nessaHelps)
        return "You let Nessa open them, so it can bring them back here."
      return `Approve this computer on ${anyOf(view.devices)}, or use your recovery code.`
    case "code":
      return "Paste the recovery code you saved."
    case "lost":
      return "This deletes your synced copies, and every page that isn’t public, from Nessa Cloud. What’s on your computers stays."
    case "asking":
      return `Open Nessa on ${anyOf(view.devices)}. It will show a number to compare.`
    case "compare":
      return `Compare this with the number on ${thatDevice(view.devices)}.`
    case "approving":
      return `Now approve it on ${thatDevice(view.devices)}.`
  }
}

function thatDevice(devices: readonly string[]): string {
  return devices.length > 0 ? anyOf(devices) : "your other device"
}
