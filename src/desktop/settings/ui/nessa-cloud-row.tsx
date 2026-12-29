import { useCallback, useContext, useEffect, useRef, useState } from "react"
import type { NessaCloudStatus } from "@nessa/client/internal"
import { useVisibilityPoll } from "../../../clock"
import { ErrorCode, useCloudSources } from "../../cloud"
import { CloudDevices } from "../../cloud-devices"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import {
  nessaCloudDetail,
  nessaCloudDirectoryText,
  nessaCloudProblem,
  nessaCloudSignInFailureText,
  tierLabel,
  noNessaCloudProblem,
  type NessaCloudGateway,
  type NessaCloudProblem,
} from "../adapters/nessa-cloud-gateway"
import { planText } from "../model/cloud-usage"
import { setting } from "../model/settings-catalogue"
import {
  CloudSyncRow,
  CloudUsageMeters,
  useAccountCloud,
  type AccountCloud,
} from "./cloud-usage"
import { NessaCloudSignInDialog } from "./nessa-cloud-sign-in-dialog"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { GlyphMark, ServiceMark } from "./service-mark"
import { NessaCloudContext } from "./settings-wiring"

export interface NessaCloudConnection {
  readonly gateway: NessaCloudGateway | undefined
  readonly status: NessaCloudStatus | undefined
  readonly unread: boolean
  readonly busy: boolean
  readonly error: NessaCloudProblem
  readonly dialogOpen: boolean
  readonly timesSignedIn: number
  readonly openDialog: () => Promise<void>
  readonly closeDialog: () => void
  readonly signIn: () => Promise<void>
  readonly cancelSignIn: () => Promise<void>
  readonly reopen: () => void
  readonly disconnect: () => Promise<void>
  readonly unlock: () => Promise<void>
  readonly reread: () => void
}

export function useNessaCloudConnection(
  onChange?: (status: NessaCloudStatus) => void,
): NessaCloudConnection {
  const gateway = useContext(NessaCloudContext)
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const reads = useRef(0)
  const actions = useRef(0)
  const acting = useRef(false)
  const reading = useRef(false)
  const wanted = useRef(false)
  const readError = useRef(false)
  const last = useRef<NessaCloudStatus>(undefined)
  const mounted = useRef(true)
  const prevGatewayRef = useRef(gateway)
  const activeGatewayRef = useRef(gateway)
  activeGatewayRef.current = gateway
  const readNow = useRef<() => void>(() => undefined)
  const heard = useRef(onChange)
  heard.current = onChange

  const [status, setStatus] = useState<NessaCloudStatus>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState(noNessaCloudProblem)
  const [readFailed, setReadFailed] = useState(false)
  const [dialogOpen, setDialogOpen] = useState(false)
  const [timesSignedIn, setTimesSignedIn] = useState(0)

  const waiting = status?.signIn?.state === "waiting"

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  useEffect(() => {
    if (prevGatewayRef.current === gateway) return
    prevGatewayRef.current = gateway
    actions.current += 1
    acting.current = false
    reading.current = false
    setBusy(false)
    last.current = undefined
    setStatus(undefined)
    setError(noNessaCloudProblem)
    setReadFailed(false)
    setDialogOpen(false)
  }, [gateway])

  useEffect(() => {
    if (!gateway) {
      readNow.current = () => undefined
      return
    }
    let current = true
    readNow.current = () => {
      if (acting.current || reading.current) return
      reading.current = true
      wanted.current = false
      const revision = ++reads.current
      setReadFailed(false)
      void gateway
        .read()
        .then((value) => {
          if (!current || revision !== reads.current) return
          reading.current = false
          const moved = signInMoved(last.current, value)
          last.current = value
          setStatus((before) => {
            if (before?.state !== value.state) heard.current?.(value)
            return value
          })
          const failed = value.signIn?.state === "failed" ? value.signIn : undefined
          if (failed) {
            const text = nessaCloudSignInFailureText(failed.cause)
            setError({ text, runId: failed.runId })
          } else {
            const connected = value.state === "connected"
            if (readError.current || (moved && connected)) setError(noNessaCloudProblem)
            if (moved && connected && value.signIn?.state !== "waiting") {
              setDialogOpen(false)
              setTimesSignedIn((times) => times + 1)
            }
          }
          readError.current = failed !== undefined
          if (wanted.current) readNow.current()
        })
        .catch((cause: unknown) => {
          if (!current || revision !== reads.current) return
          reading.current = false
          setReadFailed(true)
          readError.current = true
          setError(nessaCloudProblem(cause, "Nessa Cloud status could not be read."))
          if (wanted.current) readNow.current()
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

  useVisibilityPoll({
    enabled: Boolean(gateway && waiting),
    intervalMs: gateway?.pollMs ?? 0,
    onPoll: () => readNow.current(),
    refreshOnFocus: true,
    refreshOnVisible: true,
  })

  const answered = (owner: NessaCloudGateway, value: NessaCloudStatus): boolean => {
    if (!mounted.current || activeGatewayRef.current !== owner) return false
    last.current = value
    setStatus(value)
    heard.current?.(value)
    return true
  }

  const act = async (
    work: (activeGateway: NessaCloudGateway) => Promise<void>,
    fallbackError: string,
  ) => {
    const startedGateway = gateway
    if (!startedGateway || acting.current) return
    const actionId = ++actions.current
    acting.current = true
    wanted.current ||= reading.current
    reading.current = false
    reads.current += 1
    setBusy(true)
    readError.current = false
    setError(noNessaCloudProblem)
    try {
      if (!(await ensure())) return
      if (
        !mounted.current ||
        activeGatewayRef.current !== startedGateway ||
        actionId !== actions.current
      ) {
        return
      }
      await work(startedGateway)
    } catch (cause) {
      if (
        !mounted.current ||
        activeGatewayRef.current !== startedGateway ||
        actionId !== actions.current
      ) {
        return
      }
      setError(nessaCloudProblem(cause, fallbackError))
    } finally {
      if (actionId === actions.current) {
        acting.current = false
        if (mounted.current && activeGatewayRef.current === startedGateway) {
          setBusy(false)
          if (wanted.current) readNow.current()
        }
      }
    }
  }

  const openDialog = async () => {
    const startedGateway = gateway
    if (!startedGateway || acting.current) return
    setError(noNessaCloudProblem)
    if (!(await ensure())) return
    if (mounted.current && activeGatewayRef.current === startedGateway) {
      setDialogOpen(true)
    }
  }

  const closeDialog = () => {
    setDialogOpen(false)
  }

  const signIn = () =>
    act(async (activeGateway) => {
      const value = await activeGateway.signIn()
      if (!answered(activeGateway, value)) return
      if (value.state === "connected" && value.signIn?.state !== "waiting")
        setDialogOpen(false)
      if (value.signIn?.state === "waiting" && value.signIn.url) {
        activeGateway.open(value.signIn.url)
      }
    }, "Nessa Cloud sign-in could not start. Try again.")

  const cancelSignIn = () =>
    act(async (activeGateway) => {
      answered(activeGateway, await activeGateway.cancelSignIn())
    }, "Could not cancel Nessa Cloud sign-in. Try again.")

  const disconnect = () =>
    act(async (activeGateway) => {
      answered(activeGateway, await activeGateway.disconnect())
    }, "Nessa Cloud could not be disconnected. Try again.")

  const reopen = () => {
    const url = status?.signIn?.state === "waiting" ? status.signIn.url : undefined
    if (url) gateway?.open(url)
  }

  const unlock = async () => {
    const startedGateway = gateway
    if (!startedGateway) return
    if (
      (await ensure()) &&
      mounted.current &&
      activeGatewayRef.current === startedGateway
    ) {
      readNow.current()
    }
  }

  const reread = useCallback(() => {
    wanted.current = true
    readNow.current()
  }, [])

  return {
    gateway,
    status,
    unread: gateway === undefined || (readFailed && status === undefined),
    busy,
    error,
    dialogOpen,
    timesSignedIn,
    openDialog,
    closeDialog,
    signIn,
    cancelSignIn,
    reopen,
    disconnect,
    unlock,
    reread,
  }
}

function signInMoved(before: NessaCloudStatus | undefined, now: NessaCloudStatus) {
  return before?.state !== now.state || before.signIn?.state !== now.signIn?.state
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
  const signedIn = connected ? status.account : undefined
  const account = useAccountCloud(
    signedIn && { accountId: signedIn.account, times: cloud.timesSignedIn },
    cloud.reread,
  )
  const locked = status?.state === "locked"
  const waiting = status?.signIn?.state === "waiting"
  const detail =
    !cloud.dialogOpen && error.text ? (
      <>
        <span role="status">{error.text}</span>
        <ErrorCode runId={error.runId} />
      </>
    ) : (
      nessaCloudDetail(status, unread, entry.detail ?? "", planLine(account))
    )
  const directory = nessaCloudDirectoryText(status)

  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting="nessa-cloud"
        leading={<ServiceMark service="nessa-cloud" />}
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
              {status.signIn?.url ? (
                <RowAction
                  disabled={busy}
                  onClick={cloud.reopen}
                  data-nessa-cloud="open-again"
                >
                  Open again
                </RowAction>
              ) : null}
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
        {directory !== null ? (
          <p className="nessa-cloud-note" data-nessa-cloud-directory>
            {directory}
          </p>
        ) : undefined}
        {account.usage ? (
          <CloudUsageMeters
            view={account.usage}
            readAgain={account.readAgain}
            signInAgain={() => void cloud.openDialog()}
          />
        ) : undefined}
      </ItemRow>
      {account.sync && signedIn ? (
        <CloudSyncRow
          key={`sync ${signedIn.account}`}
          view={account.sync}
          account={account}
        />
      ) : null}
      {signedIn ? <DevicesRow key={signedIn.account} account={signedIn.account} /> : null}

      <NessaCloudSignInDialog
        open={cloud.dialogOpen}
        status={status}
        busy={busy}
        error={error}
        onOpenChange={(nextOpen) => {
          if (!nextOpen) cloud.closeDialog()
        }}
        onContinue={cloud.signIn}
        onReopenBrowser={cloud.reopen}
        onCancelSignIn={cloud.cancelSignIn}
      />
    </>
  )
}

function DevicesRow({ account }: { account: string }) {
  const { devices } = useCloudSources()
  const [isOpen, setIsOpen] = useState(false)
  return devices ? (
    <>
      <ItemRow
        data-setting="cloud-devices"
        leading={<GlyphMark icon="device" />}
        label="Devices on your account"
        control={<RowAction onClick={() => setIsOpen(true)}>See all…</RowAction>}
      />
      {isOpen ? (
        <CloudDevices account={account} onClose={() => setIsOpen(false)} />
      ) : null}
    </>
  ) : null
}

function planLine({ usage }: AccountCloud): string | undefined {
  const value = usage?.usage
  return value && planText(value, tierLabel(value.tier))
}
