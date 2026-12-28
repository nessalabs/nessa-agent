import { useContext, useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { DialogAlert } from "../../ui/dialog-alert"
import { useVaultUnlock } from "../../../vault"
import {
  boatMachines,
  refusedWords,
  rentingCloud,
  type Provider,
  type RentingCloudId,
} from "../model/rented-machines"
import { useBoatConnection } from "./boat-row"
import { ConnectCloudDialog } from "./connect-cloud-dialog"
import { ServiceDialog } from "./connect-dialog"
import { RentedMachinesContext } from "./settings-wiring"
import { useComputeAccounts, useComputeAct } from "./use-rented-machines"

type Done = (connected: boolean) => void

export default function ConnectAccount({
  service,
  onDone,
}: {
  service: Provider["id"]
  onDone: Done
}) {
  const told = useRef(false)
  const done: Done = (connected) => {
    if (told.current) return
    told.current = true
    onDone(connected)
  }
  return service === "boat" ? (
    <ConnectBoat onDone={done} />
  ) : (
    <ConnectCloud cloud={service} onDone={done} />
  )
}

function useUnlockedFirst(locked: boolean, look: () => void, onDone: Done) {
  const ensure = useVaultUnlock()
  const latest = useRef({ ensure, look, onDone })
  latest.current = { ensure, look, onDone }
  useEffect(() => {
    if (!locked) return
    void latest.current
      .ensure()
      .then((open) => (open ? latest.current.look() : latest.current.onDone(false)))
  }, [locked])
}

function useDoneOnce(connected: boolean, onDone: Done) {
  const latest = useRef(onDone)
  latest.current = onDone
  useEffect(() => {
    if (connected) latest.current(true)
  }, [connected])
}

function Unread({
  cloud,
  says,
  onAgain,
  onDone,
}: {
  cloud: Provider
  says: string
  onAgain: () => void
  onDone: Done
}) {
  return (
    <ServiceDialog
      service={cloud.id}
      title={`Connect ${cloud.name}`}
      onClose={() => onDone(false)}
      data-connect-account={cloud.id}
    >
      <DialogAlert>{says}</DialogAlert>
      <Button size="lg" onClick={onAgain}>
        Try again
      </Button>
    </ServiceDialog>
  )
}

function ConnectBoat({ onDone }: { onDone: Done }) {
  const connection = useBoatConnection()
  const { status, unread, busy, error } = connection
  const waiting = status?.signIn?.state === "waiting"
  useDoneOnce(status?.state === "connected", onDone)
  useUnlockedFirst(status?.state === "locked", connection.look, onDone)
  if (unread)
    return (
      <Unread
        cloud={boatMachines}
        says={error || "Nessa didn’t answer. Try again."}
        onAgain={connection.look}
        onDone={onDone}
      />
    )
  if (status?.state !== "disconnected") return null
  return (
    <ServiceDialog
      service="boat"
      title="Sign in to Boat"
      description={
        waiting
          ? "Finish in your browser. This closes by itself."
          : "Boat runs the work on a computer in the cloud."
      }
      facts={waiting ? [] : [{ icon: "tag", says: "Boat bills you for the machines." }]}
      onClose={() => {
        if (waiting) void connection.cancelSignIn()
        onDone(false)
      }}
      data-connect-account="boat"
      data-boat-sign-in={waiting ? "waiting" : undefined}
    >
      {error ? <DialogAlert>{error}</DialogAlert> : null}
      {status.signInAvailable === false ? (
        <DialogAlert>This Nessa build can’t sign in to Boat yet.</DialogAlert>
      ) : (
        <Button
          size="lg"
          variant={waiting ? "tinted" : undefined}
          disabled={busy}
          onClick={waiting ? connection.reopen : () => void connection.signIn()}
          data-boat-action={waiting ? "reopen" : "sign-in"}
        >
          {waiting ? "Open Boat again" : busy ? "Opening Boat…" : "Sign in with Boat"}
        </Button>
      )}
    </ServiceDialog>
  )
}

function ConnectCloud({ cloud: id, onDone }: { cloud: RentingCloudId; onDone: Done }) {
  const cloud = rentingCloud(id)
  const gateway = useContext(RentedMachinesContext)
  const accounts = useComputeAccounts(gateway)
  const account = accounts.value?.find((each) => each.cloud === id)
  const locked = accounts.refused?.refusal === "vault_locked"
  const { act, busy, refused } = useComputeAct(gateway, accounts.look)
  const [asked, setAsked] = useState(false)
  useDoneOnce(!locked && !busy && account?.connected === true, onDone)
  useUnlockedFirst(locked && !asked, () => void accounts.look(), onDone)
  if (account && (!account.connected || asked))
    return (
      <ConnectCloudDialog
        cloud={cloud}
        warns={!account.endsMachinesItself}
        connect={async (params) => {
          setAsked(true)
          await act(
            (each) => each.connect(params),
            () => onDone(true),
          )
        }}
        busy={busy}
        refused={refused}
        onClose={() => onDone(false)}
      />
    )
  if (account || locked || (!accounts.refused && !accounts.value)) return null
  return (
    <Unread
      cloud={cloud}
      says={refusedWords(
        cloud,
        accounts.refused ?? { refusal: "compute_not_configured" },
      )}
      onAgain={() => void accounts.look()}
      onDone={onDone}
    />
  )
}
