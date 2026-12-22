import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import {
  refusalOf,
  useCloudSources,
  useHeld,
  type AccountKeyChange,
  type AccountKeyStanding,
  type HeldChange,
} from "../../cloud"
import type { HeardStanding } from "../model/who-can-unlock"

export interface AccountKeyControls {
  readonly heard: HeardStanding
  readonly change: HeldChange<AccountKeyChange>
  readonly opening: boolean
  readonly send: (change: AccountKeyChange) => void
  readonly retry: () => void
  readonly readAgain: () => void
  readonly dismiss: () => void
}

export function useAccountKey(
  key: string,
  {
    newsClearsRefusal = false,
    onStillLocked,
  }: { newsClearsRefusal?: boolean; onStillLocked?: () => void } = {},
): AccountKeyControls {
  const { accountKey } = useCloudSources()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const [opening, setOpening] = useState(false)
  const clearsRefusal = useRef<() => boolean>(() => false)
  const stillLocked = useRef(onStillLocked)
  stillLocked.current = onStillLocked
  const { read, change, send, retry, dismiss, reread } = useHeld<
    AccountKeyStanding | null,
    AccountKeyChange
  >(key, {
    read: async () => (accountKey ? accountKey.standing() : null),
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
