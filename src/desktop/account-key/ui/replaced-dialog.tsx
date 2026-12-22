import {
  createContext,
  Fragment,
  useContext,
  useEffect,
  useId,
  useState,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useCloudSources } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import { replacedView, type ReplacedStep, type ReplacedView } from "../model/replaced"
import { useAccountKey, type AccountKeyControls } from "./account-key"
import { CodeForm, formId } from "./code-form"
import { onlyOpening, OpenHere } from "./open-here-dialog"
import { RestedButton } from "./rested-button"
import "./account-key.css"

export const ReplacedSeen = createContext<(version: number) => void>(() => {})

export function ReplacedDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  return <CheckReplaced controls={useAccountKey(account)} onClose={onClose} />
}

export function CheckReplaced({
  controls,
  onClose,
}: {
  controls: AccountKeyControls
  onClose: () => void
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } = controls
  const id = useId()
  const [step, setStep] = useState<ReplacedStep>("ask")
  const [typed, setTyped] = useState("")
  const seen = useContext(ReplacedSeen)
  const { vaultHere } = useCloudSources()
  const here = vaultHere?.() ?? false
  const version = heard.value?.kind === "replaced" ? heard.value.version : undefined
  useEffect(() => {
    if (here && version !== undefined) seen(version)
  }, [here, version, seen])
  const view = replacedView(heard, change, step)
  const done = view.kind === "done"
  useEffect(() => {
    if (done) onClose()
  }, [done, onClose])
  if (view.kind === "done") return null
  if (view.kind === "open_here")
    return <OpenHere controls={onlyOpening(controls)} onClose={onClose} />

  const asked = view.kind === "reading" || view.kind === "unread" ? undefined : view
  const busy = opening || asked?.busy === true
  const show = (next: ReplacedStep) => {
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
    return view.kind === "ask" ? (
      <>
        <RestedButton variant="outline" disabled={busy} onClick={() => show("code")}>
          No, take it back
        </RestedButton>
        <RestedButton
          variant="outline"
          disabled={busy}
          onClick={() => {
            setStep("ask")
            send({ kind: "accept_replaced", version: view.version })
          }}
        >
          {view.doing === "accept" ? "Going on…" : "Yes, it was me"}
        </RestedButton>
      </>
    ) : (
      <>
        <Button variant="ghost" disabled={busy} onClick={() => show("ask")}>
          Back
        </Button>
        <Button type="submit" form={formId(id)} disabled={busy || typed.trim() === ""}>
          {view.doing === "take_back" ? "Taking it back…" : "Take it back"}
        </Button>
      </>
    )
  }
  return (
    <Dialog
      open
      size="sm"
      title={view.kind === "code" ? "Take your key back" : "Did you replace your key?"}
      description={aboutReplaced(view)}
      data-account-key-replaced={view.kind}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={<Fragment key={`${view.kind} ${asked?.version}`}>{actions()}</Fragment>}
    >
      {asked && (asked.kind === "code" || asked.alert) ? (
        <div className="account-key-dialog">
          {asked.kind === "code" ? (
            <CodeForm
              id={id}
              value={typed}
              disabled={busy || asked.again !== undefined}
              onChange={setTyped}
              onSubmit={() => send({ kind: "use_recovery_code", code: typed })}
            />
          ) : null}
          {asked.alert ? <DialogAlert>{asked.alert}</DialogAlert> : null}
        </div>
      ) : null}
    </Dialog>
  )
}

function aboutReplaced(
  view: Exclude<ReplacedView, { kind: "done" | "open_here" }>,
): string {
  switch (view.kind) {
    case "reading":
      return "Checking with Nessa Cloud…"
    case "unread":
      return view.text
    case "ask":
      return "This happens when you put a new recovery code to use without the old one. If you didn’t, someone else may be using one of your devices."
    case "code":
      return "Type your recovery code. Only this computer keeps the key. You let your other devices in again afterwards."
  }
}
