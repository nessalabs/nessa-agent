import { useContext, useEffect, useId, useRef, useState } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import { agentName } from "../../workspace/model/workspace-index"
import type { AwayKeysGateway } from "../adapters/away-keys-gateway"
import {
  awayKeyWords,
  type AwayKeyRefusal,
  type AwayKeysTold,
  type AwayKeyStanding,
} from "../model/away-keys"
import { keyPage } from "../../../agents/vendors/key-pages"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { AwayKeysContext } from "./settings-wiring"

const SETTING = "away-keys"

function useAwayKeys(gateway: AwayKeysGateway | undefined) {
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const newest = useRef(0)
  const acting = useRef(false)
  const [keys, setKeys] = useState<readonly AwayKeyStanding[]>()
  const [refusal, setRefusal] = useState<AwayKeyRefusal>()
  const [busy, setBusy] = useState(false)
  const [round, setRound] = useState(0)

  const take = (told: AwayKeysTold) => {
    setRefusal(told.ok ? undefined : told.refusal)
    if (told.ok) setKeys(told.keys)
  }
  useEffect(() => {
    if (!gateway) return
    const mine = ++newest.current
    void gateway.read().then((told) => {
      if (mine === newest.current) take(told)
    })
    return () => {
      newest.current += 1
    }
  }, [gateway, settled, round])

  const act = async (call: (gateway: AwayKeysGateway) => Promise<AwayKeysTold>) => {
    if (!gateway || acting.current) return false
    acting.current = true
    setBusy(true)
    setRefusal(undefined)
    try {
      if (!(await ensure())) {
        setRefusal("vault_locked")
        return false
      }
      const told = await call(gateway)
      newest.current += 1
      take(told)
      if (!told.ok) {
        const now = await gateway.read()
        if (now.ok) setKeys(now.keys)
      }
      return told.ok
    } finally {
      acting.current = false
      setBusy(false)
    }
  }
  const look = () => setRound((n) => n + 1)
  const unlock = () => void ensure().then((open) => open && look())
  const clear = () => setRefusal(undefined)
  return { keys, refusal, busy, act, look, unlock, clear }
}

type Keys = ReturnType<typeof useAwayKeys>

export function AwayKeyRows() {
  const gateway = useContext(AwayKeysContext)
  const keys = useAwayKeys(gateway)
  const found = useContext(FoundSetting) === SETTING
  const [asking, setAsking] = useState<string>()
  const locked = keys.refusal === "vault_locked" && asking === undefined
  if (gateway && keys.keys && !locked)
    return (
      <>
        {keys.keys.map((standing, at) => (
          <AwayKeyRow
            key={standing.agent}
            standing={standing}
            keys={keys}
            found={found && at === 0}
            asking={asking === standing.agent}
            onAsk={setAsking}
          />
        ))}
        {asking === undefined ? null : (
          <AwayKeyDialog
            agent={asking}
            keys={keys}
            onClose={() => setAsking(undefined)}
          />
        )}
      </>
    )
  return (
    <ItemRow
      unavailable={!gateway}
      setting={SETTING}
      found={found}
      label={setting(SETTING).label}
      data-away-key={locked ? "locked" : keys.refusal ? "unread" : "reading"}
      detail={
        !gateway
          ? undefined
          : locked
            ? "Locked"
            : keys.refusal
              ? awayKeyWords(keys.refusal)
              : "Loading…"
      }
      control={
        locked ? (
          <RowAction disabled={keys.busy} onClick={keys.unlock}>
            Unlock
          </RowAction>
        ) : keys.refusal ? (
          <RowAction onClick={keys.look}>Try again</RowAction>
        ) : undefined
      }
    />
  )
}

function AwayKeyRow({
  standing: { agent, saved },
  keys,
  found,
  asking,
  onAsk,
}: {
  standing: AwayKeyStanding
  keys: Keys
  found: boolean
  asking: boolean
  onAsk: (agent: string) => void
}) {
  const label = `${agentName(agent)} on new machines`
  return (
    <ItemRow
      setting={SETTING}
      found={found}
      label={label}
      data-away-key={saved ? "saved" : "missing"}
      detail={
        keys.refusal && !asking
          ? awayKeyWords(keys.refusal)
          : saved
            ? "Connected"
            : "Not connected"
      }
      control={
        saved ? (
          <RowAction
            disabled={keys.busy}
            aria-label={`Disconnect ${label}`}
            data-away-key-action="remove"
            onClick={() => void keys.act((gateway) => gateway.remove(agent))}
          >
            Disconnect
          </RowAction>
        ) : (
          <RowAction
            disabled={keys.busy}
            aria-label={`Connect ${label}…`}
            data-away-key-action="add"
            onClick={() => {
              keys.clear()
              onAsk(agent)
            }}
          >
            Connect…
          </RowAction>
        )
      }
    />
  )
}

function AwayKeyDialog({
  agent,
  keys,
  onClose,
}: {
  agent: string
  keys: Keys
  onClose: () => void
}) {
  const [key, setKey] = useState("")
  const id = useId()
  const page = keyPage(agent)
  return (
    <Dialog
      open
      size="sm"
      title={`Connect ${agentName(agent)} on new machines`}
      data-away-key-dialog=""
      onOpenChange={(open) => {
        if (open) return
        keys.clear()
        onClose()
      }}
    >
      <form
        className="settings-surface settings-boat"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = key.trim()
          if (!typed) return
          void keys
            .act((gateway) => gateway.save(agent, typed))
            .then((saved) => {
              if (saved) onClose()
            })
        }}
      >
        <label htmlFor={id}>API key</label>
        <div className="settings-boat-fields">
          <input
            id={id}
            className="settings-input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder={page?.hint}
            value={key}
            onChange={(event) => setKey(event.target.value)}
            disabled={keys.busy}
          />
          <button
            className="settings-button"
            type="submit"
            disabled={!key.trim() || keys.busy}
          >
            {keys.busy ? "Connecting…" : "Connect"}
          </button>
        </div>
        <p className="settings-boat-note">
          {page ? (
            <>
              Make one in{" "}
              <a href={page.at} target="_blank" rel="noreferrer">
                {page.name}
              </a>
              .{" "}
            </>
          ) : null}
          Nessa keeps it in your vault and uses it only on machines it makes for your
          threads. That work is billed to this key.
        </p>
        {keys.refusal ? (
          <p role="alert" className="settings-boat-note settings-decisions-problem">
            {awayKeyWords(keys.refusal)}
          </p>
        ) : null}
      </form>
    </Dialog>
  )
}
