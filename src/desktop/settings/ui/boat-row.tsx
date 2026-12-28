import { useContext, useEffect, useRef, useState } from "react"
import type { BoatStatus } from "@nessa/client/internal"
import { boatSignInUnavailable, type BoatGateway } from "../adapters/boat-gateway"
import { useVisibilityPoll } from "../../../clock"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { ServiceMark } from "./service-mark"
import { useBoatGateway } from "./settings-wiring"
export interface BoatConnection {
  readonly gateway: BoatGateway | undefined
  readonly status: BoatStatus | undefined
  readonly unread: boolean
  readonly busy: boolean
  readonly error: string
  readonly signIn: () => Promise<void>
  readonly cancelSignIn: () => Promise<void>
  readonly leaveSignIn: () => void
  readonly readFailed: boolean
  readonly reopen: () => void
  readonly disconnect: () => Promise<void>
  readonly unlock: () => Promise<void>
  readonly look: () => void
}

export function signInFailureText(cause: string): string {
  switch (cause) {
    case "denied":
      return "Sign-in was cancelled on Boat."
    case "expired":
      return "Boat didn't answer in time. Try signing in again."
    case "unavailable":
      return "This Nessa build needs a matching Boat worker image. Update Nessa and try again."
    case "boat_environment_blocks_credentials":
      return "The Nessa environment in Boat blocks agent credentials. Allow connected agents there, then retry."
    default:
      return "Boat couldn't finish signing in. Try again."
  }
}

export function useBoatConnection(
  onChange?: (status: BoatStatus) => void,
  seen?: unknown,
): BoatConnection {
  const gateway = useBoatGateway()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const reads = useRef(0)
  const [status, setStatus] = useState<BoatStatus>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [readFailed, setReadFailed] = useState(false)
  const [round, setRound] = useState(0)
  const heard = useRef(onChange)
  heard.current = onChange
  const waiting = status?.signIn?.state === "waiting"
  useEffect(() => {
    let current = true
    const revision = ++reads.current
    void gateway
      ?.read()
      .then((value) => {
        if (!current || revision !== reads.current) return
        setReadFailed(false)
        setStatus((before) => {
          if (before?.state !== value.state) heard.current?.(value)
          return value
        })
        if (value.signIn?.state === "failed")
          setError(signInFailureText(value.signIn.cause ?? ""))
        else if (value.state === "connected") setError("")
      })
      .catch(() => {
        if (current && revision === reads.current) setReadFailed(true)
      })
    return () => {
      current = false
    }
  }, [gateway, round, seen, settled])
  useVisibilityPoll({
    enabled: Boolean(gateway && waiting),
    intervalMs: gateway?.pollMs ?? 0,
    onPoll: () => setRound((value) => value + 1),
    refreshOnFocus: true,
    refreshOnVisible: true,
  })
  const answered = (value: BoatStatus) => {
    setReadFailed(false)
    setStatus(value)
    onChange?.(value)
  }
  const act = async (work: (gateway: BoatGateway) => Promise<void>, failed: string) => {
    if (!gateway || busy) return
    reads.current += 1
    setBusy(true)
    setError("")
    try {
      if (!(await ensure())) return
      await work(gateway)
    } catch (cause) {
      setError(
        boatSignInUnavailable(cause) ? "This Nessa build can't sign in to Boat." : failed,
      )
    } finally {
      setBusy(false)
    }
  }
  const left = useRef(false)
  const giveUp = async (gateway: BoatGateway, mine: BoatStatus | undefined) => {
    const url = mine?.signIn?.url
    if (url === undefined) return
    try {
      const now = await gateway.read()
      if (now.signIn?.state === "waiting" && now.signIn.url === url)
        await gateway.cancelSignIn()
    } catch {
      return
    }
  }
  const leaveSignIn = () => {
    left.current = true
    if (gateway && waiting) void giveUp(gateway, status)
  }
  const signIn = () => {
    left.current = false
    return act(async (gateway) => {
      if (left.current) return
      const value = await gateway.signIn()
      if (left.current) return giveUp(gateway, value)
      answered(value)
      if (value.signIn?.state === "waiting" && value.signIn.url)
        gateway.open(value.signIn.url)
    }, "Boat sign-in could not start. Try again.")
  }
  const cancelSignIn = () =>
    act(async (gateway) => answered(await gateway.cancelSignIn()), "Try again.")
  const disconnect = () =>
    act(
      async (gateway) => answered(await gateway.disconnect()),
      "Boat could not be disconnected. Try again.",
    )
  const reopen = () => {
    const url = status?.signIn?.state === "waiting" ? status.signIn.url : undefined
    if (gateway && url) gateway.open(url)
  }
  const look = () => setRound((value) => value + 1)
  const unlock = async () => {
    if (await ensure()) look()
  }
  return {
    gateway,
    status,
    unread: status === undefined && (!gateway || readFailed),
    readFailed,
    busy,
    error: readFailed ? "Boat status could not be read." : error,
    signIn,
    cancelSignIn,
    leaveSignIn,
    reopen,
    disconnect,
    unlock,
    look,
  }
}

export function BoatConnectionFields({ connection }: { connection: BoatConnection }) {
  return (
    <div className="settings-boat">
      <BoatSignIn connection={connection} />
      {connection.error && <p role="alert">{connection.error}</p>}
    </div>
  )
}

export function BoatSignIn({ connection }: { connection: BoatConnection }) {
  const { gateway, status, busy } = connection
  if (!gateway) return <p role="status">Connect a gateway to manage Boat.</p>
  if (status?.state === "locked")
    return (
      <div className="settings-boat-fields">
        <button
          className="settings-button settings-button-primary"
          type="button"
          disabled={busy}
          onClick={() => void connection.unlock()}
          data-boat-action="unlock"
        >
          Unlock
        </button>
      </div>
    )
  if (status?.state === "connected") return null
  if (status?.signInAvailable === false)
    return <p role="status">This Nessa build can't sign in to Boat yet.</p>
  if (status?.signIn?.state === "waiting")
    return (
      <div className="settings-boat-waiting" data-boat-sign-in="waiting">
        <p role="status">Finish signing in to Boat in your browser.</p>
        <div className="settings-boat-fields">
          <button
            className="settings-button"
            type="button"
            onClick={connection.reopen}
            data-boat-action="reopen"
          >
            Open Boat again
          </button>
          <button
            className="settings-button"
            type="button"
            disabled={busy}
            onClick={() => void connection.cancelSignIn()}
            data-boat-action="cancel-sign-in"
          >
            Cancel
          </button>
        </div>
      </div>
    )
  return (
    <div className="settings-boat-fields">
      <button
        className="settings-button settings-button-primary"
        type="button"
        disabled={busy || status === undefined}
        onClick={() => void connection.signIn()}
        data-boat-action="sign-in"
      >
        {busy ? "Opening Boat…" : "Sign in with Boat"}
      </button>
    </div>
  )
}

export function BoatRow({
  onChange,
}: {
  onChange?: (state: BoatStatus["state"]) => void
} = {}) {
  const connection = useBoatConnection()
  const entry = setting("boat")
  const found = useContext(FoundSetting) === "boat"
  const { status } = connection
  const state = status?.state
  const waiting = status?.signIn?.state === "waiting"
  useEffect(() => {
    if (state !== undefined) onChange?.(state)
  }, [state, onChange])
  return (
    <ItemRow
      unavailable={!connection.gateway}
      setting="boat"
      found={found}
      leading={<ServiceMark service="boat" />}
      label={entry.label}
      data-boat-state={state ?? (connection.unread ? "unread" : "reading")}
      data-boat-sign-in={waiting ? "waiting" : undefined}
      detail={
        connection.error
          ? connection.error
          : state === "connected"
            ? status?.login
              ? `Connected as ${status.login}`
              : "Connected"
            : state === "locked"
              ? "Locked"
              : state === undefined
                ? connection.unread
                  ? undefined
                  : "Loading…"
                : waiting
                  ? "Finish in your browser"
                  : entry.detail
      }
      control={
        state === "connected" ? (
          <RowAction
            disabled={connection.busy}
            onClick={() => void connection.disconnect()}
            data-boat-action="disconnect"
          >
            Disconnect
          </RowAction>
        ) : state === "locked" ? (
          <RowAction
            disabled={connection.busy}
            onClick={() => void connection.unlock()}
            data-boat-action="unlock"
          >
            Unlock
          </RowAction>
        ) : waiting ? (
          <span className="settings-boat-status">
            <RowAction onClick={connection.reopen} data-boat-action="reopen">
              Open Boat
            </RowAction>
            <RowAction
              disabled={connection.busy}
              onClick={() => void connection.cancelSignIn()}
              data-boat-action="cancel-sign-in"
            >
              Cancel
            </RowAction>
          </span>
        ) : status?.signInAvailable === false ? null : (
          <RowAction
            disabled={connection.busy || state === undefined}
            onClick={() => void connection.signIn()}
            data-boat-action="sign-in"
          >
            Sign in with Boat
          </RowAction>
        )
      }
    />
  )
}
