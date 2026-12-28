import { Fragment, useCallback, useEffect, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ErrorCode, useCloudSources } from "../../cloud"
import { ItemRow } from "../../settings/ui/settings-controls"
import { DialogAlert } from "../../ui/dialog-alert"
import { newCodeView, type NewCodeStep, type NewCodeView } from "../model/replaced"
import { useAccountKey } from "./account-key"
import { CodeForm, formId } from "./code-form"
import "./account-key.css"

export function OwnNewCodeRow() {
  const { accountKey, vaultHere } = useCloudSources()
  return accountKey && vaultHere?.() ? <HeardNewCodeRow /> : null
}

function HeardNewCodeRow() {
  const { value, refusal } = useAccountKey("new-code").heard
  const { switching, open, close } = useSwitching()
  const waits = value?.kind === "open" && value.codeWaits === true
  return (
    <>
      {waits && refusal?.kind !== "signed_out" ? (
        <NewCodeRow>
          <Button variant="tinted" size="28" onClick={open}>
            Switch…
          </Button>
        </NewCodeRow>
      ) : null}
      {switching ? <NewCodeDialog account="new-code" onClose={close} /> : null}
    </>
  )
}

export function useSwitching() {
  const [switching, setSwitching] = useState(false)
  const open = useCallback(() => setSwitching(true), [])
  const close = useCallback(() => setSwitching(false), [])
  return { switching, open, close }
}

export function NewCodeRow({
  leading,
  children,
}: {
  leading?: ReactNode
  children: ReactNode
}) {
  return (
    <ItemRow
      data-setting="new-recovery-code"
      leading={leading}
      label="Your new recovery code"
      detail="Nessa Cloud still uses your old one. Keep both until you switch."
      control={children}
    />
  )
}

export function NewCodeDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } =
    useAccountKey(account)
  const id = useId()
  const [step, setStep] = useState<NewCodeStep>("old_code")
  const [typed, setTyped] = useState("")
  const view = newCodeView(heard, change, step)
  const done = view.kind === "done"
  useEffect(() => {
    if (done) onClose()
  }, [done, onClose])
  if (view.kind === "done") return null

  const asked = view.kind === "reading" || view.kind === "unread" ? undefined : view
  const busy = opening || asked?.busy === true
  const show = (next: NewCodeStep) => {
    dismiss()
    setTyped("")
    setStep(next)
  }
  const actions = (): ReactNode => {
    if (view.kind === "reading") return null
    if (view.kind === "unread" || view.again)
      return (
        <Button
          disabled={busy}
          onClick={view.kind === "unread" || view.again === "read" ? readAgain : retry}
        >
          Try again
        </Button>
      )
    return view.kind === "old_code" ? (
      <>
        <Button variant="tinted" disabled={busy} onClick={() => show("lost")}>
          I lost it
        </Button>
        <Button type="submit" form={formId(id)} disabled={busy || typed.trim() === ""}>
          {view.busy ? "Switching…" : "Switch"}
        </Button>
      </>
    ) : (
      <>
        <Button variant="tinted" disabled={busy} onClick={() => show("old_code")}>
          Back
        </Button>
        <Button
          disabled={busy}
          onClick={() => send({ kind: "replace_code", old: "lost" })}
        >
          {view.busy ? "Switching…" : "Switch without it"}
        </Button>
      </>
    )
  }
  return (
    <Dialog
      open
      size="md"
      title={
        view.kind === "lost" ? "Switch without your old code?" : "Switch to your new code"
      }
      description={aboutNewCode(view)}
      data-new-recovery-code={view.kind}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={<Fragment key={view.kind}>{actions()}</Fragment>}
    >
      {asked && (asked.kind === "old_code" || asked.alert) ? (
        <div className="account-key-dialog">
          {asked.kind === "old_code" ? (
            <CodeForm
              id={id}
              label="Old recovery code"
              value={typed}
              disabled={busy || asked.again !== undefined}
              onChange={setTyped}
              onSubmit={() => send({ kind: "replace_code", old: { typed } })}
            />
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

function aboutNewCode(view: Exclude<NewCodeView, { kind: "done" }>): string {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "old_code":
      return "Paste the old one, so your other devices know it’s you."
    case "lost":
      return "Your other devices will stop syncing and ask if this was you. Say yes on each of them."
  }
}
