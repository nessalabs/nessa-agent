import { useContext, useEffect, useRef, useState } from "react"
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
import { ConnectDialog } from "./connect-dialog"
import { GlyphMark, ServiceMark } from "./service-mark"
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
      leading={<GlyphMark icon="server" />}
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
      leading={<ServiceMark service={{ agent }} />}
      label={label}
      data-away-key={saved ? "saved" : "missing"}
      detail={
        keys.refusal && !asking
          ? awayKeyWords(keys.refusal)
          : saved
            ? "Connected"
            : setting(SETTING).detail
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
  const page = keyPage(agent)
  return (
    <ConnectDialog
      service={{ agent }}
      title={`Connect ${agentName(agent)}`}
      description="Used only on machines Nessa makes for your threads."
      facts={[
        { icon: "privacy", says: "Your key is kept in your vault." },
        { icon: "tag", says: "That work is billed to this key." },
      ]}
      data-away-key-dialog=""
      keysPage={page?.at}
      keysFrom={page?.name}
      fields={[{ label: "API key", hint: page?.hint, value: key, onChange: setKey }]}
      confirm={`Connect ${agentName(agent)}`}
      busy={keys.busy}
      problem={keys.refusal && awayKeyWords(keys.refusal)}
      onConnect={() =>
        void keys
          .act((gateway) => gateway.save(agent, key.trim()))
          .then((saved) => {
            if (saved) onClose()
          })
      }
      onClose={() => {
        keys.clear()
        onClose()
      }}
    />
  )
}
