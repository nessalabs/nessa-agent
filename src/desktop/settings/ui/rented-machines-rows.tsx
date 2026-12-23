import { useContext, useId, useRef, useState } from "react"
import type { ComputeAccount, ComputeCloud, ComputeGroupSummary } from "@nessa/client"
import { Dialog } from "@nessa-ui/react/dialog"
import { useNow } from "../../../clock"
import { useVaultUnlock } from "../../../vault"
import type { RentedMachinesGateway, Told } from "../adapters/rented-machines-gateway"
import {
  accountWords,
  groupWords,
  leaveWords,
  overrunWarning,
  providerWontSay,
  refusedWords,
  rentingCloud,
  rentingClouds,
  stopWords,
  type Refused,
  type RentingCloud,
} from "../model/rented-machines"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, Group, ItemRow, RowAction } from "./settings-controls"
import { RentedMachinesContext } from "./settings-wiring"
import {
  useComputeAccounts,
  useComputeGroups,
  type ComputeAccountsRead,
} from "./use-rented-machines"

const MINUTE = 60_000

function useAct(gateway: RentedMachinesGateway | undefined, after: () => Promise<void>) {
  const ensure = useVaultUnlock()
  const acting = useRef(false)
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<Refused>()
  const act = async (
    call: (gateway: RentedMachinesGateway) => Promise<Told<unknown>>,
  ): Promise<Told<unknown> | undefined> => {
    if (!gateway || acting.current) return undefined
    acting.current = true
    setBusy(true)
    setRefused(undefined)
    try {
      if (!(await ensure())) return undefined
      const told = await call(gateway)
      if (!told.ok) setRefused(told.refused)
      await after()
      return told
    } finally {
      acting.current = false
      setBusy(false)
    }
  }
  return { act, busy, refused, clear: () => setRefused(undefined) }
}

export function RentedMachinesRows() {
  const gateway = useContext(RentedMachinesContext)
  const accounts = useComputeAccounts(gateway)
  return (
    <Group title="GPU machines">
      {rentingClouds.map(({ id }) => (
        <CloudRows key={id} cloud={id} gateway={gateway} accounts={accounts} />
      ))}
    </Group>
  )
}

function CloudRows({
  cloud: id,
  gateway,
  accounts,
}: {
  cloud: ComputeCloud
  gateway: RentedMachinesGateway | undefined
  accounts: ComputeAccountsRead
}) {
  const cloud = rentingCloud(id)
  const found = useContext(FoundSetting) === id
  const ensure = useVaultUnlock()
  const account = accounts.value?.find((each) => each.cloud === id)
  const locked = accounts.refused?.refusal === "vault_locked"
  const known = locked ? undefined : account
  const connected = known?.connected === true
  const groups = useComputeGroups(gateway, id, connected)
  const { act, busy, refused, clear } = useAct(gateway, async () => {
    await accounts.look()
    await groups.look()
  })
  const [asking, setAsking] = useState(false)
  const [leaving, setLeaving] = useState(false)

  const disconnect = async (leaveMachines: boolean) => {
    const told = await act((each) =>
      each.disconnect({ cloud: id, ...(leaveMachines ? { leaveMachines } : {}) }),
    )
    setLeaving(told?.ok === false && providerWontSay(told.refused))
  }

  const state = !gateway
    ? "absent"
    : locked
      ? "locked"
      : known
        ? known.connected
          ? "connected"
          : "disconnected"
        : accounts.refused
          ? "unread"
          : "reading"
  const words =
    state === "absent"
      ? setting(id).detail
      : state === "locked"
        ? "Locked"
        : state === "reading"
          ? "Loading…"
          : state === "unread"
            ? refusedWords(cloud, accounts.refused ?? {})
            : leaving
              ? leaveWords(cloud)
              : refused
                ? refusedWords(cloud, refused)
                : connected && groups.refused
                  ? refusedWords(cloud, groups.refused)
                  : known && accountWords(cloud, known)

  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting={id}
        found={found}
        label={setting(id).label}
        detail={words}
        data-compute-state={state}
        control={
          state === "connected" ? (
            leaving ? (
              <span className="linked-actions">
                <button
                  type="button"
                  className="settings-button settings-button-danger"
                  disabled={busy}
                  onClick={() => void disconnect(true)}
                  data-compute-action="leave"
                >
                  Disconnect anyway
                </button>
                <RowAction
                  disabled={busy}
                  onClick={() => {
                    setLeaving(false)
                    clear()
                  }}
                  data-compute-action="keep"
                >
                  Keep
                </RowAction>
              </span>
            ) : (
              <RowAction
                disabled={busy}
                onClick={() => void disconnect(false)}
                data-compute-action="disconnect"
              >
                Disconnect
              </RowAction>
            )
          ) : state === "locked" ? (
            <RowAction onClick={() => void ensure()} data-compute-action="unlock">
              Unlock
            </RowAction>
          ) : state === "unread" ? (
            <RowAction onClick={() => void accounts.look()} data-compute-action="retry">
              Try again
            </RowAction>
          ) : (
            <RowAction
              disabled={busy || state === "reading"}
              onClick={() => setAsking(true)}
              data-compute-action="connect"
            >
              Connect…
            </RowAction>
          )
        }
      />
      {connected
        ? groups.value?.map((group) => (
            <GroupRow
              key={group.group}
              cloud={cloud}
              group={group}
              gateway={gateway}
              after={groups.look}
            />
          ))
        : null}
      {connected && !groups.complete ? (
        <ItemRow
          label={`More machines run at ${cloud.name}`}
          detail="Stop some of these to see the rest."
          className="settings-row-quiet"
        />
      ) : null}
      {asking && known ? (
        <ConnectDialog
          cloud={cloud}
          account={known}
          gateway={gateway}
          after={accounts.look}
          onClose={() => {
            setAsking(false)
            clear()
          }}
        />
      ) : null}
    </>
  )
}

function GroupRow({
  cloud,
  group,
  gateway,
  after,
}: {
  cloud: RentingCloud
  group: ComputeGroupSummary
  gateway: RentedMachinesGateway | undefined
  after: () => Promise<void>
}) {
  const now = useNow(MINUTE)
  const { act, busy, refused, clear } = useAct(gateway, after)
  const [confirming, setConfirming] = useState(false)
  return (
    <ItemRow
      label={group.group}
      detail={
        confirming
          ? stopWords(group)
          : refused
            ? refusedWords(cloud, refused)
            : groupWords(cloud, group, now)
      }
      data-compute-group={group.group}
      control={
        confirming ? (
          <span className="linked-actions">
            <button
              type="button"
              className="settings-button settings-button-danger"
              onClick={() => {
                setConfirming(false)
                void act((each) => each.stop({ cloud: cloud.id, group: group.group }))
              }}
              data-compute-action="confirm-stop"
            >
              Stop
            </button>
            <RowAction
              onClick={() => setConfirming(false)}
              data-compute-action="keep-running"
            >
              Keep running
            </RowAction>
          </span>
        ) : (
          <RowAction
            disabled={busy}
            onClick={() => {
              clear()
              setConfirming(true)
            }}
            data-compute-action="stop"
          >
            {busy ? "Stopping…" : "Stop"}
          </RowAction>
        )
      }
    />
  )
}

function ConnectDialog({
  cloud,
  account,
  gateway,
  after,
  onClose,
}: {
  cloud: RentingCloud
  account: ComputeAccount
  gateway: RentedMachinesGateway | undefined
  after: () => Promise<void>
  onClose: () => void
}) {
  const [keyId, setKeyId] = useState("")
  const [key, setKey] = useState("")
  const { act, busy, refused } = useAct(gateway, after)
  const id = useId()
  const whole = key.trim() !== "" && (cloud.keyId === undefined || keyId.trim() !== "")
  const connect = async () => {
    const told = await act((each) =>
      each.connect({
        cloud: cloud.id,
        ...(cloud.keyId === undefined ? {} : { keyId: keyId.trim() }),
        key: key.trim(),
      }),
    )
    if (told?.ok) onClose()
  }
  return (
    <Dialog
      open
      size="sm"
      title={`Connect ${cloud.name}`}
      data-compute-dialog={cloud.id}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <form
        className="settings-surface settings-boat"
        onSubmit={(event) => {
          event.preventDefault()
          if (whole) void connect()
        }}
      >
        {cloud.keyId === undefined ? null : (
          <>
            <label htmlFor={`${id}-id`}>{cloud.keyId}</label>
            <input
              id={`${id}-id`}
              className="settings-input"
              autoComplete="off"
              spellCheck={false}
              value={keyId}
              onChange={(event) => setKeyId(event.target.value)}
              disabled={busy}
            />
          </>
        )}
        <label htmlFor={`${id}-key`}>{cloud.key}</label>
        <div className="settings-boat-fields">
          <input
            id={`${id}-key`}
            className="settings-input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            onChange={(event) => setKey(event.target.value)}
            disabled={busy}
          />
          <button className="settings-button" type="submit" disabled={!whole || busy}>
            {busy ? "Connecting…" : "Connect"}
          </button>
        </div>
        <p className="settings-boat-note">
          Make one at{" "}
          <a href={cloud.keysPage} target="_blank" rel="noreferrer">
            {cloud.name}
          </a>
          . Nessa keeps it in your vault. Machines are paid from your {cloud.name}{" "}
          account.
        </p>
        {account.endsMachinesItself ? null : (
          <p data-compute-warning="">{overrunWarning}</p>
        )}
        {refused && <p role="alert">{refusedWords(cloud, refused)}</p>}
      </form>
    </Dialog>
  )
}
