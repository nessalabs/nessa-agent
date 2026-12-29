import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { PairingRefusalCode, refusalCode } from "@nessa/client/internal"
import { useEffect, useReducer, useRef, useState } from "react"
import {
  gatewayInvitation,
  type GatewayPairing,
  type PairingScope,
} from "../adapters/gateway-pairing"
import {
  gatewayInvitationStatus,
  reduceGatewayInvitation,
  type GatewayInvitationReceipt,
  type GatewayInvitationStatus,
} from "./gateway-invitation"
import { bytesToHex, deviceKeyFingerprint } from "../../settings/model/device-key"
import { DesktopIcon } from "../../ui/icons"
import { settingsHeadingId } from "../../settings/ui/settings-controls"
import { BackButton } from "./back-button"
import {
  LinkingOff,
  NewInvitation,
  OwnerChoice,
  SelectedInvitation,
  UnfinishedInvitations,
} from "./add-gateway-cards"

type PairingOwnerStatus = GatewayInvitationStatus

const SESSION_MS = 10 * 60 * 1_000
const PEER_READ = "peer-gateway-conversation-read"
export const NATIVE_PORT = 47650

export function listeningPort(listening: string | undefined): number {
  const port = Number(/:(\d{1,5})$/.exec(listening ?? "")?.[1])
  return Number.isInteger(port) && port > 0 && port < 65_536 ? port : NATIVE_PORT
}

export function AddGateway({
  gateway,
  onBack,
  onTurnOnLinking,
  port,
  linking,
}: {
  gateway: GatewayPairing
  onBack: () => void
  onTurnOnLinking: () => void
  port: number
  linking: boolean
}) {
  const [samePerson, setSamePerson] = useState(false)
  const [token, setToken] = useState("")
  const [signedIn, setSignedIn] = useState(false)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState("")
  const [needsRead, setNeedsRead] = useState(true)
  const [readFailed, setReadFailed] = useState(false)
  const [pending, setPending] = useState<readonly PairingOwnerStatus[]>([])
  const [selection, select] = useReducer(reduceGatewayInvitation, undefined)
  const status = selection?.status
  const fingerprint = selection?.fingerprint
  const activationStopped = selection?.activationStopped
  const page = useRef<HTMLDivElement | null>(null)
  const createButton = useRef<HTMLButtonElement | null>(null)
  const scope = useRef<PairingScope | undefined>(undefined)
  const controller = useRef<AbortController | undefined>(undefined)
  const operation = useRef<object | undefined>(undefined)
  const generation = useRef(0)
  const deadline = useRef<(() => void) | undefined>(undefined)

  function retire() {
    generation.current += 1
    operation.current = undefined
    controller.current?.abort()
    controller.current = undefined
    scope.current?.close()
    scope.current = undefined
    deadline.current?.()
    deadline.current = undefined
  }
  const invitation = status && bytesToHex(status.invitationId)
  const canCreate = signedIn && !status && !needsRead && !busy
  const hasUnfinished = pending.length > 0
  const permanentStop = activationStopped === "permanent"
  useEffect(() => {
    if (canCreate && !hasUnfinished) createButton.current?.focus()
    else page.current?.focus()
  }, [canCreate, hasUnfinished, invitation, signedIn, permanentStop])
  useEffect(() => {
    const hide = () => {
      retire()
      setToken("")
      setSignedIn(false)
      setBusy(false)
      select({ type: "clear" })
      setPending([])
      setMessage("Pairing sign-in ended. Continue to pick up where you left off.")
    }
    window.addEventListener("pagehide", hide)
    return () => {
      window.removeEventListener("pagehide", hide)
      retire()
    }
  }, [])

  async function run(action: () => Promise<void>) {
    if (operation.current) return
    const ticket = {}
    operation.current = ticket
    setBusy(true)
    const current = generation.current
    try {
      await action()
    } catch {
      if (current === generation.current) {
        setNeedsRead(true)
        setReadFailed(true)
        setMessage(
          "Not confirmed. Go back and reopen Gateway with the same choice to find saved invitations.",
        )
      }
    } finally {
      if (operation.current === ticket) {
        operation.current = undefined
        if (current === generation.current) setBusy(false)
      }
    }
  }

  async function connect() {
    const credential = samePerson ? token.trim() : undefined
    setToken("")
    const current = generation.current
    const abort = new AbortController()
    controller.current = abort
    const opened = await gateway.open(credential, abort.signal)
    if (current !== generation.current) return opened.close()
    scope.current = opened
    setSignedIn(true)
    setReadFailed(false)
    setMessage("")
    deadline.current = gateway.after(SESSION_MS, () => {
      retire()
      setSignedIn(false)
      setBusy(false)
      select({ type: "clear" })
      setPending([])
      setMessage("Pairing sign-in ended. Continue to pick up where you left off.")
    })
    await readPending(opened, current)
  }

  function currentScope() {
    if (!scope.current) throw new DOMException("Pairing closed", "AbortError")
    return scope.current
  }

  async function readPending(opened = scope.current, current = generation.current) {
    if (!opened) return
    const reply = await opened.pairing.pending()
    if (current !== generation.current) return
    const items = reply.items.filter((each) => each.class === PEER_READ)
    setPending(items)
    setNeedsRead(false)
    setReadFailed(false)
    setMessage("")
    return items
  }

  function finishReceipt() {
    retire()
    setSignedIn(false)
    setBusy(false)
  }

  function apply(receipt: GatewayInvitationReceipt) {
    const next = gatewayInvitationStatus(receipt)
    select(receipt)
    setMessage("")
    if (next.phase === "terminal") {
      if (receipt.type !== "resume" || !next.cleanupPending) finishReceipt()
    }
  }

  const fingerprintKey = status?.claimedDeviceKey && bytesToHex(status.claimedDeviceKey)
  useEffect(() => {
    if (!status?.claimedDeviceKey || status.phase === "terminal") return
    const id = status.invitationId
    const key = status.claimedDeviceKey
    let live = true
    const current = generation.current
    void deviceKeyFingerprint(Uint8Array.from(status.claimedDeviceKey))
      .then((value) => {
        if (live && current === generation.current)
          select({ type: "fingerprint", invitationId: id, key, value })
      })
      .catch(() => {
        if (live && current === generation.current)
          setMessage(
            "Fingerprint unavailable. Go back and reopen Gateway to resume this invitation.",
          )
      })
    return () => {
      live = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [invitation, fingerprintKey, status?.phase === "terminal"])

  useEffect(() => {
    if (!signedIn || !status || status.phase === "terminal") return
    const id = status.invitationId
    const opened = scope.current
    const readGeneration = generation.current
    let cancel: (() => void) | undefined
    let live = true
    const tick = () => {
      if (!live || !opened || readGeneration !== generation.current) return
      void run(async () => {
        const current = generation.current
        const next = await opened.pairing.status(id)
        if (current === generation.current) apply({ type: "read", status: next })
      }).finally(() => {
        if (live && readGeneration === generation.current)
          cancel = gateway.after(2_000, tick)
      })
    }
    cancel = gateway.after(2_000, tick)
    return () => {
      live = false
      cancel?.()
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signedIn, invitation])

  function startOver() {
    retire()
    setSignedIn(false)
    setBusy(false)
    select({ type: "clear" })
    setPending([])
    setMessage("")
  }

  async function create() {
    const current = generation.current
    try {
      const made = await currentScope().pairing.create(gatewayInvitation(samePerson))
      if (current !== generation.current) return
      apply({ type: "create", reply: made })
    } catch (error) {
      if (current !== generation.current) return
      if (refusalCode(error) !== PairingRefusalCode.PairingSlotOccupied) throw error
      const items = await readPending()
      if (!items) return
      setMessage(
        items.some((each) => each.phase === "available")
          ? "A code is already open. Resume it above to cancel it first."
          : "Another code is already open. Try the other choice, or cancel a phone’s code in Settings.",
      )
    }
  }

  function resume(invitationId: number[]) {
    void run(async () => {
      const current = generation.current
      const next = await currentScope().pairing.status(invitationId)
      if (current !== generation.current) return
      apply({ type: "resume", status: next })
    })
  }

  return (
    <div
      ref={page}
      tabIndex={-1}
      role="region"
      aria-label="Pair a gateway"
      className="devices-page devices-add-page devices-gateway-page"
      data-devices-page="add-gateway"
    >
      <BackButton onBack={onBack} />
      <div className="devices-heading">
        <PageHeader title="Pair a gateway" titleProps={{ id: settingsHeadingId }} />
        <p className="devices-muted">It reads only the chats you share with it.</p>
      </div>
      {!linking && <LinkingOff onTurnOn={onTurnOnLinking} />}
      {!signedIn && !status && (
        <form
          className="devices-gateway-step"
          onSubmit={(event) => {
            event.preventDefault()
            void run(() => connect())
          }}
        >
          <OwnerChoice
            samePerson={samePerson}
            token={token}
            busy={busy}
            onSamePerson={(next) => {
              setSamePerson(next)
              setToken("")
            }}
            onToken={setToken}
          />
          <div className="devices-actions">
            <Button
              className="devices-primary"
              variant="inverse"
              size="30"
              type="submit"
              disabled={busy || (samePerson && !token.trim())}
            >
              Continue
            </Button>
          </div>
        </form>
      )}
      {signedIn && !status && (
        <>
          {hasUnfinished && (
            <UnfinishedInvitations invitations={pending} busy={busy} onResume={resume} />
          )}
          <div className="devices-gateway-step">
            <NewInvitation samePerson={samePerson} onChange={startOver} />
            <div className="devices-actions">
              <Button
                ref={createButton}
                className="devices-primary"
                variant="inverse"
                size="30"
                disabled={!canCreate}
                onClick={() => void run(create)}
              >
                Create invitation
              </Button>
              {readFailed && (
                <Button
                  variant="tinted"
                  size="30"
                  aria-disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      await readPending()
                    })
                  }
                >
                  <DesktopIcon name="refresh" size={14} />
                  Try again
                </Button>
              )}
            </div>
          </div>
        </>
      )}
      {selection && status && (
        <div className="devices-gateway-step">
          <SelectedInvitation selection={selection} port={port} />
          <div className="devices-actions">
            {signedIn ? (
              <>
                {status.claimedDeviceKey &&
                  status.phase !== "terminal" &&
                  activationStopped !== "permanent" && (
                    <Button
                      className="devices-primary"
                      variant="inverse"
                      size="30"
                      disabled={!fingerprint}
                      aria-disabled={busy || !fingerprint}
                      onClick={() => {
                        if (busy || !fingerprint) return
                        void run(async () => {
                          const current = generation.current
                          const key = status.claimedDeviceKey
                          if (!key) return
                          const reply = await currentScope().pairing.approve(
                            status.invitationId,
                            key,
                          )
                          if (current !== generation.current) return
                          apply({ type: "approve", reply })
                          if (
                            reply.status.phase === "active" &&
                            !reply.activationStopped
                          ) {
                            finishReceipt()
                          }
                        })
                      }}
                    >
                      {status.phase === "claimed" ? "Approve" : "Retry activation"}
                    </Button>
                  )}
                <Button
                  variant="tinted"
                  size="30"
                  aria-disabled={busy}
                  onClick={() => {
                    if (busy) return
                    void run(async () => {
                      const current = generation.current
                      const next = await currentScope().pairing.cancel(
                        status.invitationId,
                      )
                      if (current !== generation.current) return
                      apply({ type: "read", status: next })
                    })
                  }}
                >
                  {status.phase === "terminal" ? "Finish removal" : "Cancel invitation"}
                </Button>
              </>
            ) : (
              <Button key="again" variant="tinted" size="30" onClick={startOver}>
                {status.cleanupPending ? "Find unfinished" : "Pair another"}
              </Button>
            )}
          </div>
        </div>
      )}
      {message && (
        <p className="devices-muted" role="alert">
          {message}
        </p>
      )}
    </div>
  )
}
