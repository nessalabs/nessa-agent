import { useCallback, useContext, useEffect, useRef, useState } from "react"
import {
  refusalWords,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import {
  permissionsAfter,
  unaskedPermissions,
  type PermissionsEvent,
  type PermissionsReader,
} from "../model/app-permissions"
import type { GatewayAsk } from "../model/setup-sheet"
import { InstalledAppsContext } from "./installed-apps-context"

export function useAppPermissions({
  appId,
  digest,
}: {
  readonly appId: string
  readonly digest: string
}) {
  const { gateway, requestId } = useContext(InstalledAppsContext)
  const [reader, setReader] =
    useState<PermissionsReader<InstalledAppsGateway>>(unaskedPermissions)
  const latest = useRef(reader)
  const asks = useRef(0)
  const step = useCallback((event: PermissionsEvent<InstalledAppsGateway>) => {
    const before = latest.current
    latest.current = permissionsAfter(before, event)
    setReader(latest.current)
    return latest.current !== before
  }, [])
  const read = useCallback(() => {
    if (!gateway) return
    const ask = ++asks.current
    if (!step({ type: "asked", source: gateway, ask })) return
    gateway.permissions(appId).then(
      ({ requested, turnedOff }) =>
        step({
          type: "answered",
          ask,
          reading: { kind: "read", requested, off: turnedOff },
        }),
      () => step({ type: "answered", ask, reading: { kind: "unread" } }),
    )
  }, [gateway, appId, step])
  useEffect(read, [read, digest])
  const change = useCallback(
    async (name: GatewayAsk, on: boolean) => {
      if (!gateway) return
      const ask = ++asks.current
      if (!step({ type: "change", source: gateway, ask, name })) return
      const settled = await gateway.setPermission(appId, name, on, requestId()).then(
        (off) => step({ type: "changed", ask, off }),
        (cause: unknown) => step({ type: "refused", ask, words: refusalWords(cause) }),
      )
      if (settled) read()
    },
    [gateway, appId, requestId, step, read],
  )
  return { reader, read, change }
}
