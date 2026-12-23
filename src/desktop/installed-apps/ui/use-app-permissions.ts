import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  GatewayReplacedError,
  permissionRefusalWords,
  permissionUntouched,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import { useRaiseFailure } from "../../toasts"
import { replaceAppCredential } from "../adapters/open-standalone-app"
import {
  permissionsAfter,
  unaskedPermissions,
  type PermissionsEvent,
  type PermissionsReader,
} from "../model/app-permissions"
import { appName } from "../model/app-name"
import { unseenRefusal } from "../model/app-changes"
import type { GatewayAsk } from "../model/setup-sheet"
import { InstalledAppsContext } from "./installed-apps-context"

interface Installed {
  readonly gateway: InstalledAppsGateway | undefined
  readonly digest: string
}

export function useAppPermissions({
  appId,
  digest,
}: {
  readonly appId: string
  readonly digest: string
}) {
  const { gateway, requestId, refresh, changes } = useContext(InstalledAppsContext)
  const source = useMemo<Installed>(() => ({ gateway, digest }), [gateway, digest])
  const [reader, setReader] = useState<PermissionsReader<Installed>>(unaskedPermissions)
  const latest = useRef(reader)
  const raise = useRaiseFailure()
  const shown = useRef(true)
  useEffect(() => {
    shown.current = true
    return () => {
      shown.current = false
    }
  }, [])
  const asks = useRef(0)
  const step = useCallback((event: PermissionsEvent<Installed>) => {
    const before = latest.current
    latest.current = permissionsAfter(before, event)
    setReader(latest.current)
    return latest.current !== before
  }, [])
  const read = useCallback(() => {
    if (!gateway) return
    const ask = ++asks.current
    if (!step({ type: "asked", source, ask })) return
    gateway.permissions(appId).then(
      ({ requested, turnedOff }) =>
        step({
          type: "answered",
          ask,
          reading: { kind: "read", requested, off: turnedOff },
        }),
      () => step({ type: "answered", ask, reading: { kind: "unread" } }),
    )
  }, [gateway, source, appId, step])
  const gatewayNow = useRef(gateway)
  useLayoutEffect(() => {
    gatewayNow.current = gateway
  }, [gateway])
  const readNow = useRef(read)
  useLayoutEffect(() => {
    readNow.current = read
  }, [read])
  useEffect(read, [read])
  const hands = useRef(0)
  const signInAgain = useCallback(async () => {
    if (!gateway) return
    const from = changes.live()
    const hand = ++hands.current
    if (!from || !step({ type: "hand", source, hand })) return
    const signedIn = await replaceAppCredential(from, appId, requestId)
    if (!signedIn && !shown.current && changes.live() !== undefined)
      raise({
        key: `app:${appId}:sign-in`,
        title: `${appName(appId)} couldn’t sign in again`,
        body: "Open it from Settings › Plugins to sign it in.",
      })
    step({ type: "handed", hand, signedIn })
  }, [gateway, source, appId, requestId, step, changes, raise])
  const signInNow = useRef(signInAgain)
  useLayoutEffect(() => {
    signInNow.current = signInAgain
  }, [signInAgain])
  const change = useCallback(
    async (name: GatewayAsk, on: boolean) => {
      if (!gateway) return
      let untouched = true
      await changes.run({ appId, change: "permission" }, async (from) => {
        const ask = ++asks.current
        if (!step({ type: "change", source, ask, name })) return
        untouched = await from.setPermission(appId, name, on, requestId()).then(
          (off) => {
            step({ type: "changed", ask, off })
            return false
          },
          (cause: unknown) => {
            if (cause instanceof GatewayReplacedError) throw cause
            const words = permissionRefusalWords(cause)
            if (!shown.current)
              raise(unseenRefusal({ appId, change: "permission" }, words))
            step({ type: "refused", ask, words })
            return permissionUntouched(cause)
          },
        )
        refresh()
      })
      if (gatewayNow.current !== gateway) return
      readNow.current()
      if (untouched) return
      await signInNow.current()
    },
    [gateway, source, appId, requestId, step, changes, refresh, raise],
  )
  const held = changes.state.running !== undefined
  return { reader, held, read, change, signInAgain }
}
