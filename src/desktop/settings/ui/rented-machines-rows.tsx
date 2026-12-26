import { useCallback, useContext, useEffect, useRef, useState } from "react"
import type { ComputeGroupSummary } from "@nessa/client/internal"
import { useNow } from "../../../clock"
import { useVaultUnlock } from "../../../vault"
import type { RentedMachinesGateway, Told } from "../adapters/rented-machines-gateway"
import {
  accountWords,
  boatMachines,
  groupWords,
  leaveWords,
  lookingWords,
  overrunWarning,
  providerWontSay,
  refusedWords,
  rentingCloud,
  rentingClouds,
  stillStopping,
  stopWords,
  type Provider,
  type Refused,
  type RentingCloud,
  type RentingCloudId,
  type Stopped,
} from "../model/rented-machines"
import { setting } from "../model/settings-catalogue"
import { ConnectDialog, type Fact } from "./connect-dialog"
import { Question } from "./question"
import { GlyphMark, ServiceMark } from "./service-mark"
import { FoundSetting, Group, ItemRow, RowAction } from "./settings-controls"
import { RentedMachinesContext } from "./settings-wiring"
import {
  useComputeAccounts,
  useComputeGroups,
  type ComputeAccountsRead,
} from "./use-rented-machines"

const MINUTE = 60_000

type ConnectParams = Parameters<RentedMachinesGateway["connect"]>[0]

type Act = (
  call: (gateway: RentedMachinesGateway) => Promise<Told<unknown>>,
  done?: () => void,
) => Promise<Told<unknown> | undefined>

function useAct(
  gateway: RentedMachinesGateway | undefined,
  after: () => Promise<unknown>,
) {
  const ensure = useVaultUnlock()
  const acting = useRef(false)
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<Refused>()
  const act: Act = async (call, done) => {
    if (!gateway || acting.current) return undefined
    acting.current = true
    setBusy(true)
    setRefused(undefined)
    try {
      if (!(await ensure())) return undefined
      const told = await call(gateway)
      if (told.ok) done?.()
      else setRefused(told.refused)
      await after()
      return told
    } finally {
      acting.current = false
      setBusy(false)
    }
  }
  const clear = useCallback(() => setRefused(undefined), [])
  return { act, busy, refused, clear }
}

export function RentedMachinesRows() {
  const gateway = useContext(RentedMachinesContext)
  const accounts = useComputeAccounts(gateway)
  return (
    <Group title="Rented machines" even>
      <BoatRows gateway={gateway} accounts={accounts} />
      {rentingClouds.map(({ id }) => (
        <CloudRows key={id} cloud={id} gateway={gateway} accounts={accounts} />
      ))}
    </Group>
  )
}

function BoatRows({
  gateway,
  accounts,
}: {
  gateway: RentedMachinesGateway | undefined
  accounts: ComputeAccountsRead
}) {
  const connected = accounts.value?.some(
    (each) => each.cloud === boatMachines.id && each.connected,
  )
  const groups = useComputeGroups(gateway, "boat", connected === true)
  if (connected !== true) return null
  return (
    <>
      {groups.refused ? (
        <ItemRow
          leading={<ServiceMark service="boat" />}
          label={`Machines at ${boatMachines.name}`}
          detail={refusedWords(boatMachines, groups.refused)}
          data-compute-state="unread"
        />
      ) : null}
      {groups.value?.map((group) => (
        <GroupRow
          key={group.group}
          cloud={boatMachines}
          group={group}
          gateway={gateway}
          after={groups.look}
        />
      ))}
    </>
  )
}

function CloudRows({
  cloud: id,
  gateway,
  accounts,
}: {
  cloud: RentingCloudId
  gateway: RentedMachinesGateway | undefined
  accounts: ComputeAccountsRead
}) {
  const cloud = rentingCloud(id)
  const found = useContext(FoundSetting) === id
  const ensure = useVaultUnlock()
  const account = accounts.value?.find((each) => each.cloud === id)
  const locked = accounts.refused?.refusal === "vault_locked"
  const connected = !locked && account?.connected === true
  const groups = useComputeGroups(gateway, id, connected)
  const { act, busy, refused, clear } = useAct(gateway, () =>
    Promise.all([accounts.look(), groups.look()]),
  )
  const [asking, setAsking] = useState(false)
  const [connecting, setConnecting] = useState(false)
  const [leaving, setLeaving] = useState<Refused>()

  const seen = useRef({ connected, groups: groups.value })
  useEffect(() => {
    const before = seen.current
    seen.current = { connected, groups: groups.value }
    if (before.connected !== connected) {
      setAsking(false)
      setLeaving(undefined)
      if (refused?.refusal !== "compute_unrecorded") clear()
    } else if (connected && !busy && before.groups !== groups.value) {
      setLeaving(undefined)
      clear()
    }
  }, [connected, groups.value, busy, refused, clear])

  const disconnect = async (leaveMachines: boolean) => {
    setLeaving(undefined)
    const told = await act((each) =>
      each.disconnect({ cloud: id, ...(leaveMachines ? { leaveMachines } : {}) }),
    )
    if (told?.ok === false && providerWontSay(told.refused)) setLeaving(told.refused)
  }
  const connect = async (params: ConnectParams) => {
    setConnecting(true)
    try {
      await act(
        (each) => each.connect(params),
        () => setAsking(false),
      )
    } finally {
      setConnecting(false)
    }
  }

  const state = !gateway
    ? "absent"
    : locked
      ? "locked"
      : connected
        ? "connected"
        : accounts.refused
          ? "unread"
          : account
            ? "disconnected"
            : "reading"
  const words = {
    absent: undefined,
    locked: "Locked",
    reading: "Loading…",
    unread: accounts.refused && refusedWords(cloud, accounts.refused),
    connected: account && accountWords(cloud, account),
    disconnected: connecting && !asking ? "Connecting…" : setting(id).detail,
  }[state]
  const shown = state === "connected" || state === "disconnected"
  const problem =
    refused ?? (connected ? (groups.refused ?? accounts.refused) : undefined)

  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting={id}
        found={found}
        leading={<ServiceMark service={id} />}
        label={setting(id).label}
        detail={words}
        data-compute-state={state}
        control={
          state === "connected" ? (
            <RowAction
              disabled={busy}
              onClick={() => void disconnect(false)}
              data-compute-action="disconnect"
            >
              Disconnect
            </RowAction>
          ) : state === "locked" ? (
            <RowAction
              onClick={() =>
                void ensure().then((open) => (open ? accounts.look() : undefined))
              }
              data-compute-action="unlock"
            >
              Unlock
            </RowAction>
          ) : state === "unread" ? (
            <RowAction onClick={() => void accounts.look()} data-compute-action="retry">
              Try again
            </RowAction>
          ) : (
            <RowAction
              disabled={busy || state === "reading"}
              onClick={() => {
                clear()
                setAsking(true)
              }}
              data-compute-action="connect"
            >
              Connect…
            </RowAction>
          )
        }
      >
        {shown && problem && !asking ? (
          <p role="alert" className="settings-boat-note settings-decisions-problem">
            {refusedWords(cloud, problem)}
          </p>
        ) : connected && groups.value === undefined ? (
          <p role="status" className="settings-boat-note">
            {lookingWords}
          </p>
        ) : null}
      </ItemRow>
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
      {connected && groups.complete === false ? (
        <ItemRow
          leading={<GlyphMark icon="server" />}
          label={`More machines run at ${cloud.name}`}
          detail="Stop some of these to see the rest."
          className="settings-row-quiet"
        />
      ) : null}
      {asking && account ? (
        <ConnectCloudDialog
          cloud={cloud}
          warns={!account.endsMachinesItself}
          connect={connect}
          busy={busy}
          refused={refused}
          onClose={() => {
            setAsking(false)
            if (!busy) clear()
          }}
        />
      ) : null}
      {leaving ? (
        <Question
          name="compute"
          title={`Disconnect ${cloud.name} anyway?`}
          says={leaveWords(cloud, leaving)}
          keep="Keep"
          confirm="Disconnect anyway"
          onKeep={() => {
            setLeaving(undefined)
            clear()
          }}
          onConfirm={() => void disconnect(true)}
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
  cloud: Provider
  group: ComputeGroupSummary
  gateway: RentedMachinesGateway | undefined
  after: () => Promise<void>
}) {
  const now = useNow(MINUTE)
  const { act, busy, refused, clear } = useAct(gateway, after)
  const [confirming, setConfirming] = useState(false)
  const [stopped, setStopped] = useState<Stopped>()
  const stopping = busy || stillStopping(group, stopped, now)
  const label = stopping ? "Stopping…" : "Stop"
  return (
    <>
      <ItemRow
        leading={<GlyphMark icon="server" />}
        label={group.group}
        detail={groupWords(cloud, group, now)}
        data-compute-group={group.group}
        control={
          <RowAction
            disabled={stopping}
            aria-label={`${label} ${group.group}`}
            onClick={() => {
              clear()
              setConfirming(true)
            }}
            data-compute-action="stop"
          >
            {label}
          </RowAction>
        }
      >
        {refused ? (
          <p role="alert" className="settings-boat-note settings-decisions-problem">
            {refusedWords(cloud, refused)}
          </p>
        ) : null}
      </ItemRow>
      {confirming ? (
        <Question
          name="compute"
          title={`Stop ${group.group}?`}
          says={stopWords(group)}
          keep="Keep running"
          confirm="Stop"
          onKeep={() => setConfirming(false)}
          onConfirm={() => {
            setConfirming(false)
            void act(
              (each) => each.stop({ cloud: cloud.id, group: group.group }),
              () => setStopped({ endsAt: group.endsAtSeconds, atMs: now }),
            )
          }}
        />
      ) : null}
    </>
  )
}

function ConnectCloudDialog({
  cloud,
  warns,
  connect,
  busy,
  refused,
  onClose,
}: {
  cloud: RentingCloud
  warns: boolean
  connect: (params: ConnectParams) => Promise<void>
  busy: boolean
  refused: Refused | undefined
  onClose: () => void
}) {
  const [keyId, setKeyId] = useState("")
  const [key, setKey] = useState("")
  const facts: readonly Fact[] = [
    { icon: "privacy", says: "Your key is kept in your vault." },
    { icon: "tag", says: `${cloud.name} bills you for the machines.` },
    ...(warns
      ? [{ icon: "timer", says: overrunWarning, "data-compute-warning": "" } as const]
      : []),
  ]
  return (
    <ConnectDialog
      service={cloud.id}
      title={`Connect ${cloud.name}`}
      description={setting(cloud.id).detail}
      facts={facts}
      data-compute-dialog={cloud.id}
      keysPage={cloud.keysPage}
      keysFrom={cloud.name}
      fields={[
        ...(cloud.keyId === undefined
          ? []
          : [
              {
                label: cloud.keyId,
                hint: cloud.keyIdHint,
                value: keyId,
                onChange: setKeyId,
                shown: true,
              },
            ]),
        { label: cloud.key, hint: cloud.keyHint, value: key, onChange: setKey },
      ]}
      confirm={`Connect ${cloud.name}`}
      busy={busy}
      problem={refused && refusedWords(cloud, refused)}
      onConnect={() =>
        void connect({
          cloud: cloud.id,
          ...(cloud.keyId === undefined ? {} : { keyId: keyId.trim() }),
          key: key.trim(),
        })
      }
      onClose={onClose}
    />
  )
}
