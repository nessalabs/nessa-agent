import { Fragment, useEffect, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { DeviceFigure, type DeviceFigureKind } from "@nessa-ui/react/device-figure"
import { Dialog } from "@nessa-ui/react/dialog"
import { useNow } from "../../../clock"
import { ErrorCode } from "../../cloud"
import { dayOf } from "../../model/when"
import { DialogAlert } from "../../ui/dialog-alert"
import { computersView, type Computer, type ComputersView } from "../model/computers"
import { useKeyDevices } from "./account-key"
import { CodeForm, formId } from "./code-form"
import { RestedButton } from "./rested-button"
import "./account-key.css"

export function ComputersDialog({
  account,
  nessaHelps,
  onClose,
}: {
  account: string
  nessaHelps: boolean
  onClose: () => void
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } =
    useKeyDevices(account)
  const now = useNow(60_000)
  const id = useId()
  const [removing, setRemoving] = useState<Computer>()
  const [typed, setTyped] = useState("")
  const view = computersView(heard, change, removing)
  const closed = view.kind === "closed"
  const removed = view.kind === "list" && removing !== undefined
  useEffect(() => {
    if (closed) onClose()
  }, [closed, onClose])
  useEffect(() => {
    if (!removed) return
    dismiss()
    setRemoving(undefined)
    setTyped("")
  }, [removed, dismiss])
  if (view.kind === "closed") return null

  const busy = opening || (view.kind === "remove" && view.busy)
  const show = (next: Computer | undefined) => {
    dismiss()
    setTyped("")
    setRemoving(next)
  }
  const actions = (): ReactNode => {
    switch (view.kind) {
      case "reading":
        return null
      case "unread":
        return (
          <Button disabled={busy} onClick={readAgain}>
            Try again
          </Button>
        )
      case "list":
        return view.alert ? (
          <Button disabled={busy} onClick={readAgain}>
            Try again
          </Button>
        ) : (
          <Button onClick={onClose}>Done</Button>
        )
      case "remove":
        return view.again ? (
          <Button disabled={busy} onClick={view.again === "read" ? readAgain : retry}>
            Try again
          </Button>
        ) : (
          <>
            <Button variant="tinted" disabled={busy} onClick={() => show(undefined)}>
              Back
            </Button>
            {view.step === "take_key" ? (
              <Button
                type="submit"
                form={formId(id)}
                variant="destructive"
                disabled={busy || typed.trim() === ""}
              >
                {view.busy ? "Removing…" : "Remove"}
              </Button>
            ) : (
              <RestedButton
                key={view.step}
                variant="destructive"
                disabled={busy}
                onClick={() =>
                  send({ kind: "sign_out_device", deviceId: view.computer.deviceId })
                }
              >
                {signOutLabel(view)}
              </RestedButton>
            )}
          </>
        )
    }
  }
  return (
    <Dialog
      open
      size={view.kind === "remove" ? "sm" : "md"}
      className={view.kind === "remove" ? undefined : "account-key-devices"}
      title={
        view.kind !== "remove"
          ? "Devices on your account"
          : view.step === "sign_out_too"
            ? `Sign ${view.computer.label} out too?`
            : `Remove ${view.computer.label}?`
      }
      description={aboutComputers(view, nessaHelps)}
      data-account-key-computers={view.kind}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={<Fragment key={view.kind}>{actions()}</Fragment>}
    >
      {view.kind === "list" ? (
        <div className="account-key-dialog">
          <ul className="account-key-computers">
            {view.computers.map((computer) => (
              <li key={computer.deviceId} data-account-key-computer={computer.deviceId}>
                <span className="account-key-computer-figure">
                  <DeviceFigure
                    kind={figures[computer.kind]}
                    dimmed={!computer.signedIn}
                  />
                </span>
                <span className="account-key-computer-name">
                  {computer.label}
                  <span className="account-key-hint">{aboutComputer(computer, now)}</span>
                </span>
                {computer.here ? null : (
                  <Button
                    variant="tinted"
                    size="28"
                    aria-label={`Remove ${computer.label}`}
                    onClick={() => show(computer)}
                  >
                    Remove…
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {view.alert ? <DialogAlert>{view.alert}</DialogAlert> : null}
          <ErrorCode runId={view.runId} />
        </div>
      ) : view.kind === "remove" &&
        (view.step === "take_key" || view.alert || view.runId) ? (
        <div className="account-key-dialog">
          {view.step === "take_key" ? (
            <CodeForm
              id={id}
              value={typed}
              disabled={busy || view.again !== undefined}
              onChange={setTyped}
              onSubmit={() =>
                send({
                  kind: "remove_device",
                  deviceId: view.computer.deviceId,
                  code: typed,
                })
              }
            />
          ) : null}
          {view.alert ? <DialogAlert>{view.alert}</DialogAlert> : null}
          <ErrorCode runId={view.runId} />
        </div>
      ) : view.kind === "unread" && view.runId ? (
        <div className="account-key-dialog">
          <ErrorCode runId={view.runId} />
        </div>
      ) : null}
    </Dialog>
  )
}

function signOutLabel({
  step,
  busy,
}: Extract<ComputersView, { kind: "remove" }>): string {
  if (step === "sign_out_too") return busy ? "Signing out…" : "Sign out"
  return busy ? "Removing…" : "Remove"
}

const kinds: Readonly<Record<Computer["kind"], string>> = {
  computer: "Computer",
  phone: "Phone",
  browser: "Browser",
}

const figures: Readonly<Record<Computer["kind"], DeviceFigureKind>> = {
  computer: "monitor",
  phone: "phone",
  browser: "monitor",
}

function aboutComputer(
  { here, kind, opens, signedIn, nessaLetInAt }: Computer,
  now: number,
): string {
  return [
    here ? "This computer" : kinds[kind],
    signedIn ? undefined : "Signed out",
    nessaLetInAt === undefined
      ? undefined
      : `Let in by Nessa on ${dayOf(nessaLetInAt, now)}`,
    opens === false ? "Can’t open synced artifacts" : undefined,
  ]
    .filter((each) => each !== undefined)
    .join(" · ")
}

function aboutComputers(
  view: Exclude<ComputersView, { kind: "closed" }>,
  nessaHelps: boolean,
): string | undefined {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "list":
      return undefined
    case "remove":
      if (view.step === "sign_out_too")
        return "It can’t open your synced artifacts any more, but it’s still signed in to your account."
      if (view.step === "sign_out")
        return "It’s signed out of your account at once. What it already has stays on it."
      if (nessaHelps)
        return "It can’t open anything new, but keeps what it already has. Nessa can’t open your things after this until you allow it again, and computers it let in may have to ask."
      return "It can’t open anything new, but keeps what it already has. A computer you let in with only the recovery code may have to ask again."
  }
}
