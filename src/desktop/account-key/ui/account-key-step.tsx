import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useVaultUnlock, VaultRecoveryCodeDialog } from "../../../vault"
import { useCloudSources, type CloudRefusal } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import { makingView, newMaking, type AccountKeyStepEnd } from "../model/making"
import { refusalText } from "../model/refusals"
import { useAccountKey, type AccountKeyControls } from "./account-key"
import { OpenHere } from "./open-here-dialog"

interface StepProps {
  readonly account: string
  readonly onEnd: (end: AccountKeyStepEnd) => void
}

export function AccountKeyStep({ account, onEnd }: StepProps) {
  const { accountKey } = useCloudSources()
  const ensure = useVaultUnlock()
  const [unlocked, setUnlocked] = useState(false)
  const latest = useRef(onEnd)
  latest.current = onEnd
  const ended = useRef(false)
  const end = useCallback((how: AccountKeyStepEnd) => {
    if (ended.current) return
    ended.current = true
    latest.current(how)
  }, [])
  useEffect(() => {
    let live = true
    void ensure().then((opened) => {
      if (!live) return
      if (opened) setUnlocked(true)
      else end({ kind: "cancelled" })
    })
    return () => {
      live = false
    }
  }, [ensure, end])
  if (!accountKey)
    return <Problem refusal={{ kind: "not_available" }} onEnd={end} busy={false} />
  return unlocked ? <Making account={account} onEnd={end} /> : null
}

function Making({ account, onEnd }: StepProps) {
  const [session, setSession] = useState(newMaking)
  const [told, setTold] = useState<CloudRefusal>()
  const quiet = useRef(true)
  const controls = useAccountKey(account, {
    onStillLocked: () => {
      if (quiet.current) onEnd({ kind: "cancelled" })
    },
  })
  const { heard, change, opening, send, retry, readAgain } = controls
  const view = makingView(heard, change, session)
  const refusal = view.kind === "problem" ? view.refusal : undefined
  if (refusal && told?.kind !== refusal.kind) setTold(refusal)
  quiet.current = told === undefined && view.kind !== "open_here"

  const create = useRef(() => {})
  create.current = () => send({ kind: "create" })
  const sends = view.kind === "send" && !opening
  useEffect(() => {
    if (!sends) return
    setSession((now) => ({ ...now, sent: true }))
    create.current()
  }, [sends])
  const ready = view.kind === "ready"
  useEffect(() => {
    if (ready) onEnd({ kind: "ready" })
  }, [ready, onEnd])

  const cancel = () => onEnd({ kind: "cancelled" })
  if (view.kind === "open_here")
    return <OpenHere controls={withoutCreate(controls)} onClose={cancel} />
  if (view.kind === "make_code" && !opening)
    return (
      <VaultRecoveryCodeDialog
        onConfirmed={() => {
          setSession({ sent: true, codeMade: true })
          create.current()
        }}
        onCancel={cancel}
      />
    )
  if (ready || told === undefined) return null
  const again = view.kind === "problem" ? view.again : undefined
  const actions = { read: readAgain, retry, send: () => create.current() }
  return (
    <Problem
      refusal={told}
      onEnd={onEnd}
      busy={opening || refusal === undefined}
      onAgain={again ? actions[again] : undefined}
    />
  )
}

function withoutCreate(controls: AccountKeyControls): AccountKeyControls {
  const { change } = controls
  return change.kind !== "none" && change.change.kind === "create"
    ? { ...controls, change: { kind: "none" } }
    : controls
}

function Problem({
  refusal,
  busy,
  onAgain,
  onEnd,
}: {
  refusal: CloudRefusal
  busy: boolean
  onAgain?: (() => void) | undefined
  onEnd: (end: AccountKeyStepEnd) => void
}) {
  const close = () => onEnd({ kind: "failed", refusal })
  return (
    <Dialog
      open
      size="sm"
      title="Nessa couldn’t make your key"
      description="You need one before anything is synced or shared privately."
      data-account-key-step=""
      onOpenChange={(open) => {
        if (!open) close()
      }}
      footer={
        <>
          <Button variant="outline" onClick={close}>
            Close
          </Button>
          {onAgain || busy ? (
            <Button disabled={busy} onClick={onAgain}>
              {busy ? "Trying again…" : "Try again"}
            </Button>
          ) : null}
        </>
      }
    >
      <div className="account-key-dialog">
        <DialogAlert>{refusalText(refusal)}</DialogAlert>
      </div>
    </Dialog>
  )
}
