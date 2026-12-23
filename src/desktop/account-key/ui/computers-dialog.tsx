import { Fragment, useEffect, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ErrorCode } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import { computersView, type Computer, type ComputersView } from "../model/computers"
import { useKeyDevices } from "./account-key"
import { CodeForm, formId } from "./code-form"
import "./account-key.css"

export function ComputersDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } =
    useKeyDevices(account)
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
            <Button variant="ghost" disabled={busy} onClick={() => show(undefined)}>
              Back
            </Button>
            <Button
              type="submit"
              form={formId(id)}
              variant="destructive"
              disabled={busy || typed.trim() === ""}
            >
              {view.busy ? "Removing…" : "Remove"}
            </Button>
          </>
        )
    }
  }
  return (
    <Dialog
      open
      size="sm"
      title={view.kind === "remove" ? `Remove ${view.computer.label}?` : "Your computers"}
      description={aboutComputers(view)}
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
                <span className="account-key-computer-name">
                  {computer.label}
                  {computer.here || computer.kind === "server" ? (
                    <span className="account-key-hint">
                      {computer.here ? "This computer" : "Server"}
                    </span>
                  ) : null}
                </span>
                {computer.here ? null : (
                  <Button
                    variant="outline"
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
      ) : view.kind === "remove" ? (
        <div className="account-key-dialog">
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

function aboutComputers(view: Exclude<ComputersView, { kind: "closed" }>): string {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "list":
      return "These can open your synced artifacts and private pages, or may be able to soon."
    case "remove":
      return "It can’t open anything new, but keeps what it already has. A computer you let in with only the recovery code may have to ask again."
  }
}
