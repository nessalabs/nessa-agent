import { useContext, useEffect, useRef, useState } from "react"
import type { Agent37Status } from "@nessa/client/internal"
import { agent37Failure, type Agent37Gateway } from "../adapters/agent37-gateway"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import { setting } from "../model/settings-catalogue"
import { ConnectDialog } from "./connect-dialog"
import { ServiceMark } from "./service-mark"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { useAgent37Gateway } from "./settings-wiring"

/**
 * Agent37's connection, read and changed in one place. Every page that shows
 * it uses this hook, so a status read that a save, removal or unlock has
 * overtaken is dropped here, once, for all of them.
 */
export function useAgent37Connection() {
  const gateway = useAgent37Gateway()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const reads = useRef(0)
  const [status, setStatus] = useState<Agent37Status>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [round, setRound] = useState(0)
  const [readFailed, setReadFailed] = useState(false)
  useEffect(() => {
    let current = true
    const revision = ++reads.current
    setReadFailed(false)
    void gateway
      ?.read()
      .then((value) => {
        if (current && revision === reads.current) setStatus(value)
      })
      .catch(() => {
        if (current && revision === reads.current) {
          setReadFailed(true)
          setError("Agent37 status could not be read.")
        }
      })
    return () => {
      current = false
    }
  }, [gateway, round, settled])
  /** Runs one change; a read still out when it starts can no longer land. */
  const act = async (
    action: (gateway: Agent37Gateway) => Promise<Agent37Status>,
    fallback: (cause: unknown) => string,
  ): Promise<boolean> => {
    if (!gateway || busy) return false
    reads.current += 1
    setBusy(true)
    setError("")
    try {
      if (!(await ensure())) return false
      setStatus(await action(gateway))
      return true
    } catch (cause) {
      setError(fallback(cause))
      return false
    } finally {
      setBusy(false)
    }
  }
  return {
    gateway,
    status,
    state: status?.state,
    unread: status === undefined && (!gateway || readFailed),
    readFailed,
    busy,
    error,
    save: (key: string) => act((gateway) => gateway.save(key.trim()), agent37Failure),
    disconnect: () =>
      act(
        (gateway) => gateway.disconnect(),
        () => "Agent37 could not be disconnected. Try again.",
      ),
    /** Opens the vault, then reads again through the one read above. */
    unlock: () => void ensure().then((open) => open && setRound((n) => n + 1)),
    forgetError: () => setError(""),
    retry: () => {
      setError("")
      setRound((n) => n + 1)
    },
  }
}

/**
 * Settings › Accounts › Agent37: where it stands and one button. The key is
 * pasted in a dialog that Connect… opens. Which cloud a thread uses is its
 * channel's choice, or the default cloud's (`DefaultCloudRow`).
 */
export function Agent37Row({
  onChange,
}: {
  /** Hears each state the row comes to read, so a page around it can follow. */
  onChange?: (state: Agent37Status["state"]) => void
} = {}) {
  const {
    gateway,
    state,
    unread,
    readFailed,
    busy,
    error,
    save,
    disconnect,
    unlock,
    forgetError,
    retry,
  } = useAgent37Connection()
  const found = useContext(FoundSetting) === "agent37"
  const entry = setting("agent37")
  const [asking, setAsking] = useState(false)
  useEffect(() => {
    if (state !== undefined) onChange?.(state)
  }, [state, onChange])
  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting="agent37"
        found={found}
        leading={<ServiceMark service="agent37" />}
        label={entry.label}
        data-agent37-state={state ?? (unread ? "unread" : "reading")}
        detail={
          !gateway
            ? undefined
            : !asking && error
              ? error
              : state === "connected"
                ? "Connected"
                : state === "locked"
                  ? "Locked"
                  : state === undefined
                    ? "Loading…"
                    : entry.detail
        }
        control={
          state === "connected" ? (
            <RowAction
              disabled={busy}
              data-agent37-action="disconnect"
              onClick={() => void disconnect()}
            >
              Disconnect
            </RowAction>
          ) : readFailed && state === undefined ? (
            // Whether Agent37 is connected is unknown: never offer to
            // replace a key that may be saved.
            <RowAction data-agent37-action="retry" onClick={retry}>
              Try again
            </RowAction>
          ) : state === "locked" ? (
            <RowAction disabled={busy} data-agent37-action="unlock" onClick={unlock}>
              Unlock
            </RowAction>
          ) : (
            <RowAction
              data-agent37-action="connect"
              onClick={() => {
                forgetError()
                setAsking(true)
              }}
            >
              Connect…
            </RowAction>
          )
        }
      />
      {asking ? (
        <Agent37KeyDialog
          busy={busy}
          resting={!gateway}
          problem={error || undefined}
          onConnect={(key) =>
            void save(key).then((saved) => {
              if (saved) setAsking(false)
            })
          }
          onClose={() => setAsking(false)}
        />
      ) : null}
    </>
  )
}

function Agent37KeyDialog({
  busy,
  resting,
  problem,
  onConnect,
  onClose,
}: {
  busy: boolean
  resting: boolean
  problem?: string
  onConnect: (key: string) => void
  onClose: () => void
}) {
  const [key, setKey] = useState("")
  return (
    <ConnectDialog
      service="agent37"
      title="Connect Agent37"
      description={setting("agent37").detail}
      facts={[
        { icon: "privacy", says: "Your key is kept in your vault." },
        { icon: "tag", says: "Agent37 bills you for the workspaces." },
      ]}
      data-agent37-dialog=""
      keysPage="https://www.agent37.com/dashboard/cloud/api-keys"
      keysFrom="Agent37"
      fields={[{ label: "API key", hint: "sk_live_…", value: key, onChange: setKey }]}
      confirm="Connect Agent37"
      busy={busy}
      resting={resting}
      problem={problem}
      onConnect={() => onConnect(key)}
      onClose={onClose}
    />
  )
}
