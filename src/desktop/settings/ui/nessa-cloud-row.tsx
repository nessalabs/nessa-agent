import { useContext, useEffect, useRef, useState } from "react"
import {
  NessaCloudAccountError,
  type NessaCloudProvider,
  type NessaCloudStatus,
} from "@nessa/client"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import {
  nessaCloudDetail,
  nessaCloudErrorText,
  nessaCloudSignInFailureText,
} from "../model/nessa-cloud"
import { setting } from "../model/settings-catalogue"
import { NessaCloudSignInDialog } from "./nessa-cloud-sign-in-dialog"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { NessaCloudContext } from "./settings-wiring"

export interface NessaCloudConnection {
  readonly gateway: NessaCloudGateway | undefined
  readonly status: NessaCloudStatus | undefined
  readonly unread: boolean
  readonly busy: boolean
  readonly error: string
  readonly dialogOpen: boolean
  readonly openDialog: () => Promise<void>
  readonly closeDialog: () => void
  readonly signIn: (provider: NessaCloudProvider) => Promise<void>
  readonly cancelSignIn: () => Promise<void>
  readonly reopen: () => void
  readonly disconnect: () => Promise<void>
  readonly unlock: () => Promise<void>
}

export function useNessaCloudConnection(
  onChange?: (status: NessaCloudStatus) => void,
): NessaCloudConnection {
  const gateway = useContext(NessaCloudContext)
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const reads = useRef(0)
  const acting = useRef(false)
  const reading = useRef(false)
  const mounted = useRef(true)
  const readNow = useRef<() => void>(() => undefined)
  const heard = useRef(onChange)
  heard.current = onChange

  const [status, setStatus] = useState<NessaCloudStatus>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [readFailed, setReadFailed] = useState(false)
  const [dialogOpen, setDialogOpen] = useState(false)

  const waiting = status?.signIn?.state === "waiting"

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  useEffect(() => {
    if (!gateway) {
      readNow.current = () => undefined
      return
    }
    let current = true
    readNow.current = () => {
      if (acting.current || reading.current) return
      reading.current = true
      const revision = ++reads.current
      setReadFailed(false)
      void gateway
        .read()
        .then((value) => {
          reading.current = false
          if (!current || revision !== reads.current) return
          setStatus((before) => {
            if (before?.state !== value.state) heard.current?.(value)
            return value
          })
          if (value.signIn?.state === "failed") {
            setError(nessaCloudSignInFailureText(value.signIn.cause))
          } else if (value.state === "connected") {
            setError("")
            setDialogOpen(false)
          }
        })
        .catch(() => {
          reading.current = false
          if (current && revision === reads.current) {
            setReadFailed(true)
            setError("Nessa Cloud status could not be read.")
          }
        })
    }
    reads.current += 1
    reading.current = false
    readNow.current()
    return () => {
      current = false
      reading.current = false
      readNow.current = () => undefined
    }
  }, [gateway, settled])

  useEffect(() => {
    if (!gateway || !waiting) return
    const again = () => readNow.current()
    const onVisible = () => {
      if (document.visibilityState === "visible") again()
    }
    const timer = window.setInterval(again, gateway.pollMs)
    window.addEventListener("focus", again)
    document.addEventListener("visibilitychange", onVisible)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", again)
      document.removeEventListener("visibilitychange", onVisible)
    }
  }, [gateway, waiting])

  const answered = (value: NessaCloudStatus) => {
    if (!mounted.current) return
    setStatus(value)
    onChange?.(value)
    if (value.state === "connected") {
      setDialogOpen(false)
    }
  }

  const act = async (
    work: (activeGateway: NessaCloudGateway) => Promise<void>,
    fallbackError: string,
  ) => {
    if (!gateway || acting.current) return
    acting.current = true
    reads.current += 1
    setBusy(true)
    setError("")
    try {
      if (!(await ensure())) return
      await work(gateway)
    } catch (cause) {
      if (!mounted.current) return
      const refusal = cause instanceof NessaCloudAccountError ? cause.refusal : undefined
      setError(nessaCloudErrorText(refusal, fallbackError))
    } finally {
      acting.current = false
      if (mounted.current) setBusy(false)
    }
  }

  const openDialog = async () => {
    if (!gateway || acting.current) return
    setError("")
    if (!(await ensure())) return
    if (mounted.current) setDialogOpen(true)
  }

  const closeDialog = () => {
    setDialogOpen(false)
  }

  const signIn = (provider: NessaCloudProvider) =>
    act(async (activeGateway) => {
      const value = await activeGateway.signIn(provider)
      answered(value)
      if (value.signIn?.state === "waiting" && value.signIn.url) {
        activeGateway.open(value.signIn.url)
      }
    }, "Nessa Cloud sign-in could not start. Try again.")

  const cancelSignIn = () =>
    act(
      async (activeGateway) => answered(await activeGateway.cancelSignIn()),
      "Could not cancel Nessa Cloud sign-in. Try again.",
    )

  const disconnect = () =>
    act(
      async (activeGateway) => answered(await activeGateway.disconnect()),
      "Nessa Cloud could not be disconnected. Try again.",
    )

  const reopen = () => {
    const url = status?.signIn?.state === "waiting" ? status.signIn.url : undefined
    if (url) gateway?.open(url)
  }

  const unlock = async () => {
    if (await ensure()) readNow.current()
  }

  return {
    gateway,
    status,
    unread: gateway === undefined || (readFailed && status === undefined),
    busy,
    error,
    dialogOpen,
    openDialog,
    closeDialog,
    signIn,
    cancelSignIn,
    reopen,
    disconnect,
    unlock,
  }
}

export function NessaCloudRow({
  onChange,
}: {
  onChange?: (status: NessaCloudStatus) => void
}) {
  const entry = setting("nessa-cloud")
  const found = useContext(FoundSetting) === "nessa-cloud"
  const cloud = useNessaCloudConnection(onChange)
  const { gateway, status, unread, busy, error } = cloud
  const connected = status?.state === "connected"
  const locked = status?.state === "locked"
  const waiting = status?.signIn?.state === "waiting"
  const detail = nessaCloudDetail(status, unread, entry.detail ?? "")

  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting="nessa-cloud"
        label={entry.label}
        detail={detail}
        found={found}
        data-nessa-cloud-state={status?.state ?? (unread ? "unread" : "reading")}
        control={
          status === undefined ? null : locked ? (
            <RowAction
              disabled={busy}
              onClick={() => void cloud.unlock()}
              data-nessa-cloud="unlock"
            >
              Unlock
            </RowAction>
          ) : waiting ? (
            <span className="settings-boat-status">
              <RowAction
                disabled={busy}
                onClick={cloud.reopen}
                data-nessa-cloud="open-again"
              >
                Open again
              </RowAction>
              <RowAction
                disabled={busy}
                onClick={() => void cloud.cancelSignIn()}
                data-nessa-cloud="cancel"
              >
                Cancel
              </RowAction>
            </span>
          ) : connected ? (
            <RowAction
              disabled={busy || !gateway}
              onClick={() => void cloud.disconnect()}
              data-nessa-cloud="disconnect"
            >
              Disconnect
            </RowAction>
          ) : (
            <RowAction
              disabled={busy || !gateway}
              onClick={() => void cloud.openDialog()}
              data-nessa-cloud="sign-in"
            >
              Sign in…
            </RowAction>
          )
        }
      >
        {error ? (
          <p role="alert" className="settings-boat-note" data-nessa-cloud="error">
            {error}
          </p>
        ) : null}
      </ItemRow>

      <NessaCloudSignInDialog
        open={cloud.dialogOpen}
        status={status}
        busy={busy}
        error={error}
        onOpenChange={(nextOpen) => {
          if (!nextOpen) cloud.closeDialog()
        }}
        onChooseProvider={cloud.signIn}
        onReopenBrowser={cloud.reopen}
        onCancelSignIn={cloud.cancelSignIn}
      />
    </>
  )
}
