import { Fragment, useEffect, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import type { AccountKeyChange } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import {
  anyOf,
  newSession,
  openingView,
  sawStanding,
  type OpeningView,
} from "../model/opening"
import { useAccountKey, type AccountKeyControls } from "./account-key"
import { CodeForm, formId } from "./code-form"
import { RestedButton } from "./rested-button"
import { SharedNumber } from "./shared-number"
import "./account-key.css"

export function OpenHereDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  return <OpenHere controls={useAccountKey(account)} onClose={onClose} />
}

const opensThings: readonly AccountKeyChange["kind"][] = [
  "ask_devices",
  "confirm",
  "stop_asking",
  "use_recovery_code",
]

export function onlyOpening(controls: AccountKeyControls): AccountKeyControls {
  const { change } = controls
  return change.kind === "none" || opensThings.includes(change.change.kind)
    ? controls
    : { ...controls, change: { kind: "none" } }
}

export function OpenHere({
  controls: { heard, change, opening, send, retry, readAgain, dismiss },
  onClose,
}: {
  controls: AccountKeyControls
  onClose: () => void
}) {
  const id = useId()
  const [typing, setTyping] = useState(false)
  const [typed, setTyped] = useState("")
  const [session, setSession] = useState(newSession)
  const seen = sawStanding(session, heard.value?.kind, change)
  if (seen !== session) setSession(seen)
  const view = openingView(heard, change, typing, seen)
  const done = view.kind === "done"
  useEffect(() => {
    if (done) onClose()
  }, [done, onClose])
  if (view.kind === "done") return null

  const asked = view.kind === "reading" || view.kind === "unread" ? undefined : view
  const busy = opening || asked?.busy === true
  const again = asked?.again !== undefined
  const shows = asked !== undefined && !["ask", "asking"].includes(asked.kind)
  const showCode = (next: boolean) => {
    dismiss()
    setTyped("")
    setTyping(next)
  }
  const stop = () => send({ kind: "stop_asking" })
  const useCode = (
    <Button variant="ghost" disabled={busy} onClick={() => showCode(true)}>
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
            <Button disabled={busy} onClick={() => send({ kind: "ask_devices" })}>
              {busy ? "Asking…" : "Ask my devices"}
            </Button>
          </>
        )
      case "code":
        return (
          <>
            <Button variant="ghost" disabled={busy} onClick={() => showCode(false)}>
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
      case "compare":
        return (
          <>
            <RestedButton variant="outline" disabled={busy} onClick={stop}>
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
            <Button variant="outline" disabled={busy} onClick={stop}>
              Stop asking
            </Button>
          </>
        )
    }
  }
  return (
    <Dialog
      open
      size="sm"
      title={
        view.kind === "compare"
          ? "Do the numbers match?"
          : "Open your things on this computer"
      }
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
        </div>
      ) : null}
    </Dialog>
  )
}

function aboutOpening(view: Exclude<OpeningView, { kind: "done" }>): string {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "ask":
      return `Approve this computer on ${anyOf(view.devices)}, or use your recovery code.`
    case "code":
      return "Type or paste the recovery code from where you saved it."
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
