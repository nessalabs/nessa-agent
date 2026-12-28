import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import type {
  ComputeAccount,
  ComputeCloud,
  ComputeGroupSummary,
} from "@nessa/client/internal"
import { useVisibilityPoll } from "../../../clock"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import type { RentedMachinesGateway, Told } from "../adapters/rented-machines-gateway"
import type { Refused } from "../model/rented-machines"

const LOOK_EVERY_MS = 30_000

export interface Held<T> {
  readonly value: T | undefined
  readonly refused: Refused | undefined
}

interface Read<T> extends Held<T> {
  readonly ask: unknown
}

export function useNewestRead<T>(ask: (() => Promise<Told<T>>) | undefined): Held<T> & {
  readonly look: () => Promise<void>
} {
  const [read, setRead] = useState<Read<T>>()
  const newest = useRef(0)
  const out = useRef<Promise<void>>(undefined)
  const look = useCallback(() => {
    if (!ask) return Promise.resolve()
    const mine = ++newest.current
    const reading = ask().then((told) => {
      if (mine !== newest.current) return
      out.current = undefined
      setRead((before) => ({
        ask,
        value: told.ok ? told.value : before?.ask === ask ? before.value : undefined,
        refused: told.ok ? undefined : told.refused,
      }))
    })
    out.current = reading
    return reading
  }, [ask])
  useEffect(() => {
    void look()
    return () => {
      newest.current += 1
      out.current = undefined
    }
  }, [look])
  useVisibilityPoll({
    enabled: ask !== undefined,
    intervalMs: LOOK_EVERY_MS,
    onPoll: () => out.current ?? look(),
    refreshOnFocus: true,
    mode: "after-settle",
  })
  const current = read?.ask === ask ? read : undefined
  return { value: current?.value, refused: current?.refused, look }
}

export interface ComputeAccountsRead extends Held<readonly ComputeAccount[]> {
  readonly look: () => Promise<void>
}

export function useComputeAccounts(
  gateway: RentedMachinesGateway | undefined,
): ComputeAccountsRead {
  const settled = useVaultSettled()
  const ask = useMemo(() => gateway && (() => gateway.accounts()), [gateway])
  const { value, refused, look } = useNewestRead(ask)
  const seen = useRef(settled)
  useEffect(() => {
    if (seen.current === settled) return
    seen.current = settled
    void look()
  }, [settled, look])
  return { value: value?.items, refused, look }
}

export interface GroupsRead extends Held<readonly ComputeGroupSummary[]> {
  readonly complete: boolean | undefined
  readonly look: () => Promise<void>
}

export function useComputeGroups(
  gateway: RentedMachinesGateway | undefined,
  cloud: ComputeCloud,
  connected: boolean,
): GroupsRead {
  const ask = useMemo(
    () => (gateway && connected ? () => gateway.groups(cloud) : undefined),
    [gateway, cloud, connected],
  )
  const { value, refused, look } = useNewestRead(ask)
  return { value: value?.items, refused, complete: value?.complete, look }
}

type Act = (
  call: (gateway: RentedMachinesGateway) => Promise<Told<unknown>>,
  done?: () => void,
) => Promise<Told<unknown> | undefined>

export function useComputeAct(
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
