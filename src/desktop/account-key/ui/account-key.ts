import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import {
  refusalOf,
  useCloudSources,
  useHeld,
  type AccountKeyChange,
  type AccountKeySource,
  type AccountKeyStanding,
  type HeldChange,
  type KeyDevice,
} from "../../cloud"
import type { Heard } from "../model/who-can-unlock"

export interface AccountKeyControls<T = AccountKeyStanding> {
  readonly heard: Heard<T>
  readonly change: HeldChange<AccountKeyChange>
  readonly opening: boolean
  readonly send: (change: AccountKeyChange) => void
  readonly retry: () => void
  readonly readAgain: () => void
  readonly dismiss: () => void
}

interface Options {
  readonly newsClearsRefusal?: boolean
  readonly onStillLocked?: () => void
}

const readsStanding = (accountKey: AccountKeySource) => accountKey.standing()
const readsDevices = (accountKey: AccountKeySource) => accountKey.devices()

export function useAccountKey(key: string, options?: Options): AccountKeyControls {
  return useKeyPart(key, readsStanding, options)
}

export function useKeyDevices(key: string): AccountKeyControls<readonly KeyDevice[]> {
  return useKeyPart(key, readsDevices)
}

function useKeyPart<T>(
  key: string,
  reads: (accountKey: AccountKeySource) => Promise<T>,
  { newsClearsRefusal = false, onStillLocked }: Options = {},
): AccountKeyControls<T> {
  const { accountKey } = useCloudSources()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const [opening, setOpening] = useState(false)
  const clearsRefusal = useRef<() => boolean>(() => false)
  const stillLocked = useRef(onStillLocked)
  stillLocked.current = onStillLocked
  const { read, change, send, retry, dismiss, reread } = useHeld<
    T | null,
    AccountKeyChange
  >(key, {
    read: async () => (accountKey ? reads(accountKey) : null),
    ...(accountKey
      ? {
          change: (id, next) => accountKey.change(id, next),
          follow: (changed) =>
            accountKey.follow(() => {
              if (!clearsRefusal.current()) changed()
            }),
        }
      : {}),
  })
  clearsRefusal.current = () => {
    if (!newsClearsRefusal || change.kind !== "refused") return false
    dismiss()
    return true
  }
  const lastSettled = useRef(settled)
  useEffect(() => {
    if (lastSettled.current === settled) return
    lastSettled.current = settled
    reread()
  }, [settled, reread])
  const afterUnlock = useCallback(
    async (then: () => void) => {
      setOpening(true)
      try {
        if (await ensure()) then()
        else stillLocked.current?.()
      } finally {
        setOpening(false)
      }
    },
    [ensure],
  )
  const unsure = change.kind === "unsure"
  const failed =
    read.kind === "failed" ? read : read.kind === "read" ? read.stale : undefined
  const value = read.kind === "read" ? (read.value ?? undefined) : undefined
  const error = failed?.error
  const heard = useMemo(
    () => ({ value, refusal: error === undefined ? undefined : refusalOf(error) }),
    [value, error],
  )
  return {
    heard,
    change,
    opening,
    send: (next) =>
      void afterUnlock(() => {
        if (unsure) dismiss()
        send(next)
      }),
    retry: () => void afterUnlock(retry),
    readAgain: () => void afterUnlock(reread),
    dismiss,
  }
}

export function onlyAbout(
  controls: AccountKeyControls,
  kinds: readonly AccountKeyChange["kind"][],
): AccountKeyControls {
  const { change } = controls
  return change.kind === "none" || kinds.includes(change.change.kind)
    ? controls
    : { ...controls, change: { kind: "none" } }
}
