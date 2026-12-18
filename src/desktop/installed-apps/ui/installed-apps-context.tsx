import {
  createContext,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import type { InstalledApp } from "@nessa/client"
import { canInstallApps, keepOnlyInstalledApps } from "../../../host"
import type { SandboxOrigin } from "../../widgets/app/application/ports"
import type { InstalledAppsGateway } from "../adapters/installed-apps-gateway"
import type { OutsideKeysGateway } from "../adapters/outside-keys-gateway"

export type InstalledAppsListing =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "ready"; readonly apps: readonly InstalledApp[] }

export interface InstalledAppsContextValue {
  readonly gateway: InstalledAppsGateway | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  readonly sandbox: SandboxOrigin | undefined
  /** Whether this host can place an installed app: the desktop app, unless composition says. */
  readonly installable: boolean
  /** A fresh request id per change, so a retried change is the same one. */
  readonly requestId: () => string
  readonly listing: InstalledAppsListing
  readonly mountedApps: readonly InstalledApp[]
  readonly refresh: () => void
  readonly markChanged: () => void
  readonly setMounted: (
    appId: string,
    sidebar: boolean,
  ) => Promise<InstalledApp | undefined>
}

export const InstalledAppsContext = createContext<InstalledAppsContextValue>({
  gateway: undefined,
  outsideKeys: undefined,
  sandbox: undefined,
  installable: false,
  requestId: () => crypto.randomUUID(),
  listing: { kind: "ready", apps: [] },
  mountedApps: [],
  refresh: () => {},
  markChanged: () => {},
  setMounted: async () => undefined,
})

export function InstalledAppsProvider({
  gateway,
  outsideKeys,
  sandbox,
  requestId,
  installable,
  children,
}: {
  gateway: InstalledAppsGateway | undefined
  outsideKeys?: OutsideKeysGateway
  sandbox?: SandboxOrigin
  requestId?: () => string
  installable?: boolean
  children: ReactNode
}) {
  const canInstall = installable ?? canInstallApps()
  const [listing, setListing] = useState<InstalledAppsListing>(
    gateway ? { kind: "reading" } : { kind: "ready", apps: [] },
  )
  const [nonce, setNonce] = useState(0)
  const revision = useRef(0)
  const changes = useRef(0)
  const mountedRef = useRef(true)
  const gatewayRef = useRef(gateway)
  gatewayRef.current = gateway
  const mountEpoch = useRef(new Map<string, number>())
  const makeRequestId = useMemo(
    () => requestId ?? (() => crypto.randomUUID()),
    [requestId],
  )

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  const refresh = useCallback(() => setNonce((n) => n + 1), [])
  const markChanged = useCallback(() => {
    changes.current += 1
  }, [])

  useEffect(() => {
    if (!gateway) {
      revision.current += 1
      setListing({ kind: "ready", apps: [] })
      return
    }
    const current = ++revision.current
    const since = changes.current
    gateway
      .installed()
      .then((apps) => {
        if (current !== revision.current) return
        if (since !== changes.current) {
          setNonce((n) => n + 1)
          return
        }
        setListing({ kind: "ready", apps })
        if (canInstall) {
          void keepOnlyInstalledApps(apps.map((app) => app.appId)).catch(() => undefined)
        }
      })
      .catch(() => {
        if (current !== revision.current) return
        setListing((prev) => (prev.kind === "ready" ? prev : { kind: "unread" }))
      })
    return () => {
      revision.current += 1
    }
  }, [gateway, nonce, canInstall])

  const setMounted = useCallback(
    async (appId: string, sidebar: boolean): Promise<InstalledApp | undefined> => {
      const targetGateway = gatewayRef.current
      if (!targetGateway) return undefined
      const epoch = (mountEpoch.current.get(appId) ?? 0) + 1
      mountEpoch.current.set(appId, epoch)
      changes.current += 1
      const updated = await targetGateway.setMounted(appId, sidebar, makeRequestId())
      if (
        !mountedRef.current ||
        gatewayRef.current !== targetGateway ||
        mountEpoch.current.get(appId) !== epoch
      ) {
        return undefined
      }
      changes.current += 1
      revision.current += 1
      setListing((prev) =>
        prev.kind === "ready"
          ? {
              kind: "ready",
              apps: prev.apps.map((entry) =>
                entry.appId === appId
                  ? { ...entry, mountedSidebar: updated.mountedSidebar }
                  : entry,
              ),
            }
          : prev,
      )
      setNonce((n) => n + 1)
      return updated
    },
    [makeRequestId],
  )

  const mountedApps = useMemo(
    () =>
      listing.kind === "ready"
        ? listing.apps.filter((app) => app.mountedSidebar === true)
        : [],
    [listing],
  )

  const value = useMemo<InstalledAppsContextValue>(
    () => ({
      gateway,
      outsideKeys,
      sandbox,
      installable: canInstall,
      requestId: makeRequestId,
      listing,
      mountedApps,
      refresh,
      markChanged,
      setMounted,
    }),
    [
      gateway,
      outsideKeys,
      sandbox,
      canInstall,
      makeRequestId,
      listing,
      mountedApps,
      refresh,
      markChanged,
      setMounted,
    ],
  )

  return (
    <InstalledAppsContext.Provider value={value}>
      {children}
    </InstalledAppsContext.Provider>
  )
}
