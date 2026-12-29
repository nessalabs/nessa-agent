import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useVaultUnlock } from "../../../vault"
import { VaultRecoveryCodeDialog } from "../../../vault/settings"
import { ErrorCode, runOf, useCloudSources, type CloudRefusal } from "../../cloud"
import { RadioList } from "../../teams/ui/radio-list"
import { DialogAlert } from "../../ui/dialog-alert"
import {
  makingText,
  makingView,
  newMaking,
  type AccountKeyStepEnd,
} from "../model/making"
import type { HeardStanding } from "../model/who-can-unlock"
import { useAccountKey } from "./account-key"
import { OpenHere } from "./open-here-dialog"
import { CheckReplaced } from "./replaced-dialog"
import "./account-key.css"

interface StepProps {
  readonly account: string
  readonly onEnd: (end: AccountKeyStepEnd) => void
}

export function AccountKeyStep({ account, onEnd }: StepProps) {
  const { accountKey } = useCloudSources()
  const latest = useRef(onEnd)
  latest.current = onEnd
  const ended = useRef(false)
  const end = useCallback((how: AccountKeyStepEnd) => {
    if (ended.current) return
    ended.current = true
    latest.current(how)
  }, [])
  useEffect(returnsFocus, [])
  return accountKey ? (
    <Unlocking account={account} onEnd={end} />
  ) : (
    <Problem refusal={{ kind: "not_available" }} onEnd={end} busy={false} />
  )
}

function returnsFocus() {
  const from = document.activeElement
  return () => {
    setTimeout(() => {
      const { ownerDocument: page } = from ?? {}
      if (from instanceof HTMLElement && page?.activeElement === page?.body) from.focus()
    })
  }
}

function Unlocking({ account, onEnd }: StepProps) {
  const ensure = useVaultUnlock()
  const [unlocked, setUnlocked] = useState(false)
  useEffect(() => {
    let live = true
    void ensure().then((opened) => {
      if (!live) return
      if (opened) setUnlocked(true)
      else onEnd({ kind: "cancelled" })
    })
    return () => {
      live = false
    }
  }, [ensure, onEnd])
  return unlocked ? <Making account={account} onEnd={onEnd} /> : null
}

function Making({ account, onEnd }: StepProps) {
  const { vaultHere } = useCloudSources()
  const [session, setSession] = useState(newMaking)
  const [told, setTold] = useState<CloudRefusal>()
  const [askedOver, setAskedOver] = useState<HeardStanding>()
  const opensHere = useRef(false)
  const controls = useAccountKey(account, {
    onStillLocked: () => {
      if (!opensHere.current) onEnd({ kind: "cancelled" })
    },
  })
  const { heard, change, opening, send, retry, readAgain, dismiss } = controls
  const view = makingView(heard, change, session, {
    opening,
    vaultHere: vaultHere?.() ?? false,
  })
  const refusal = view.kind === "problem" ? view.refusal : undefined
  if (refusal && !isTold(told, refusal)) setTold(refusal)
  if (view.kind === "make_code" && session.code === "unasked")
    setSession({ ...session, code: "asked" })
  opensHere.current = view.kind === "open_here" || view.kind === "check_replaced"

  const create = useRef(() => {})
  create.current = () =>
    send({ kind: "create", ...(session.nessaHelps ? { nessaHelps: true } : {}) })
  const sends = view.kind === "send"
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
  if (view.kind === "open_here") return <OpenHere controls={controls} onClose={cancel} />
  if (view.kind === "check_replaced")
    return <CheckReplaced controls={controls} onClose={cancel} />
  if (view.kind === "tell")
    return (
      <OnlyYou
        offersHelp={view.offersHelp}
        onGoOn={(nessaHelps) => {
          if (change.kind === "refused") dismiss()
          setSession((now) => ({ ...now, nessaHelps, told: true, sent: false }))
        }}
        onCancel={cancel}
      />
    )
  if (view.kind === "make_code")
    return (
      <VaultRecoveryCodeDialog
        onConfirmed={() => {
          setTold(undefined)
          setSession((now) => ({ ...now, told: true, sent: true, code: "made" }))
          create.current()
        }}
        onCancel={cancel}
      />
    )
  if (ready || told === undefined) return null
  const again = view.kind === "problem" ? view.again : undefined
  const rereading = again === "read" && askedOver === heard
  const read = () => {
    if (change.kind === "refused") {
      dismiss()
      setSession((now) => ({ ...now, sent: false }))
    }
    readAgain()
  }
  const tryAgain = (act: () => void) => () => {
    setAskedOver(heard)
    act()
  }
  const actions = { read, retry, send: () => create.current() }
  return (
    <Problem
      refusal={told}
      onEnd={onEnd}
      busy={refusal === undefined || rereading}
      onAgain={again && !rereading ? tryAgain(actions[again]) : undefined}
    />
  )
}

const openers = [
  {
    nessaHelps: false,
    name: "Only me",
    detail:
      "Even Nessa can’t get them back if you lose every device and your recovery code.",
  },
  {
    nessaHelps: true,
    name: "Me and Nessa",
    detail: "Sign in to get them back. Nessa can open them too.",
  },
] as const

function OnlyYou({
  offersHelp,
  onGoOn,
  onCancel,
}: {
  offersHelp: boolean
  onGoOn: (nessaHelps: boolean) => void
  onCancel: () => void
}) {
  const [nessaHelps, setNessaHelps] = useState(false)
  const title = offersHelp ? "Who can open your things?" : "Only you can open your things"
  return (
    <Dialog
      open
      size="md"
      title={title}
      description={offersHelp ? undefined : openers[0].detail}
      data-account-key-only-you=""
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" onClick={onCancel}>
            Cancel
          </Button>
          <Button onClick={() => onGoOn(offersHelp && nessaHelps)}>
            {offersHelp ? "Continue" : "I understand"}
          </Button>
        </>
      }
    >
      {offersHelp ? (
        <RadioList
          label={title}
          items={openers.map((opener) => ({
            key: opener.name,
            checked: opener.nessaHelps === nessaHelps,
            onPick: () => setNessaHelps(opener.nessaHelps),
            content: (
              <span className="account-key-opener">
                {opener.name}
                <span className="account-key-hint">{opener.detail}</span>
              </span>
            ),
          }))}
        />
      ) : null}
    </Dialog>
  )
}

function isTold(told: CloudRefusal | undefined, refusal: CloudRefusal): boolean {
  return (
    told !== undefined &&
    makingText(told) === makingText(refusal) &&
    runOf(told) === runOf(refusal)
  )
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
      size="md"
      title="Nessa couldn’t make your key"
      description="You need one before anything is synced or shared privately."
      data-account-key-step=""
      onOpenChange={(open) => {
        if (!open) close()
      }}
      footer={
        <>
          <Button variant="tinted" onClick={close}>
            Close
          </Button>
          {onAgain || busy ? (
            <Button aria-disabled={busy} onClick={onAgain}>
              {busy ? "Trying again…" : "Try again"}
            </Button>
          ) : null}
        </>
      }
    >
      <div className="account-key-dialog">
        <DialogAlert>{makingText(refusal)}</DialogAlert>
        <ErrorCode runId={runOf(refusal)} />
      </div>
    </Dialog>
  )
}
