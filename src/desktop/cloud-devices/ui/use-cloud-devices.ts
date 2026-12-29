import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import {
  refusalOf,
  useCloudSources,
  useHeld,
  type CloudDevice,
  type DeviceSignOut,
  type HeldChange,
} from "../../cloud"
import type { HeardDevices } from "../model/devices-view"

export interface CloudDevicesControls {
  readonly heard: HeardDevices
  readonly change: HeldChange<DeviceSignOut>
  readonly opening: boolean
  readonly signOut: (deviceId: string) => void
  readonly retry: () => void
  readonly readAgain: () => void
  readonly dismiss: () => void
}

export function useCloudDevices(key: string): CloudDevicesControls {
  const { devices } = useCloudSources()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const [opening, setOpening] = useState(false)
  const { read, change, send, retry, dismiss, reread } = useHeld<
    readonly CloudDevice[] | null,
    DeviceSignOut
  >(key, {
    read: async () => (devices ? devices.devices() : null),
    ...(devices
      ? {
          change: (id, next) => devices.change(id, next),
          follow: (changed) => devices.follow(changed),
        }
      : {}),
  })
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
      } finally {
        setOpening(false)
      }
    },
    [ensure],
  )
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
    signOut: (deviceId) => void afterUnlock(() => send({ kind: "sign_out", deviceId })),
    retry: () => void afterUnlock(retry),
    readAgain: () => void afterUnlock(reread),
    dismiss,
  }
}
