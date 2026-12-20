import {
  createContext,
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { AppCapability, type AppPackage, type AppReview, type InstalledApp } from "@nessa/client"
import { acceptAppSetup, canInstallApps, keepOnlyInstalledApps } from "../../../host"
import {
  closedSheet,
  setupAnswer,
  sheetReducer,
  type SetupAnswer,
  type SheetEvent,
} from "../model/setup-sheet"
import { SetupSheet } from "./setup-sheet"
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
  /**
   * The one ask (PLUGIN-003): the setup sheet for `review`, then, on Set up,
   * the computer told what was left on, the app installed with its own
   * project, what was turned off kept off, and the app pinned where it asked.
   * Answers whether it was set up; Cancel is false.
   */
  readonly setUp: (pkg: AppPackage, review: AppReview) => Promise<boolean>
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
  setUp: async () => false,
})

const CAPABILITIES: readonly string[] = Object.values(AppCapability)

function isCapability(name: string): name is AppCapability {
  return CAPABILITIES.includes(name)
}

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

  const [sheet, dispatchSheet] = useReducer(sheetReducer, closedSheet)
  const sheetRef = useRef(sheet)
  sheetRef.current = sheet
  const pending = useRef<
    { readonly seq: number; readonly resolve: (answer: SetupAnswer | undefined) => void } | undefined
  >(undefined)
  const settle = useCallback((answer: SetupAnswer | undefined) => {
    const waiting = pending.current
    pending.current = undefined
    waiting?.resolve(answer)
  }, [])
  const sheetEvent = useCallback(
    (event: SheetEvent) => {
      const current = sheetRef.current
      if (event.type === "setUp") {
        const answer = setupAnswer(current)
        if (answer && pending.current?.seq === answer.seq) settle(answer)
      }
      if (event.type === "cancel" && current.kind === "open") settle(undefined)
      dispatchSheet(event)
    },
    [settle],
  )
  const ask = useCallback(
    (review: AppReview) =>
      new Promise<SetupAnswer | undefined>((resolve) => {
        settle(undefined)
        pending.current = { seq: sheetRef.current.seq + 1, resolve }
        dispatchSheet({
          type: "open",
          appId: review.appId,
          digest: review.digest,
          asks: [...review.requestedCapabilities, ...review.desktop],
          place: review.place,
          trust: "local",
        })
      }),
    [settle],
  )
  useEffect(() => () => settle(undefined), [settle])

  const setUp = useCallback(
    async (pkg: AppPackage, review: AppReview): Promise<boolean> => {
      const targetGateway = gatewayRef.current
      if (!targetGateway || !canInstall) return false
      const answer = await ask(review)
      if (!answer) return false
      changes.current += 1
      await acceptAppSetup(review, pkg, answer.computer)
      const project = await targetGateway.projectDefaults()
      try {
        await targetGateway.install(pkg, review.digest, makeRequestId(), project)
        for (const permission of answer.turnedOff.filter(isCapability))
          await targetGateway.setPermission(review.appId, permission, false, makeRequestId())
      } finally {
        refresh()
      }
      if (answer.pin) await setMounted(review.appId, true)
      return true
    },
    [ask, canInstall, makeRequestId, refresh, setMounted],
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
      setUp,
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
      setUp,
    ],
  )

  return (
    <InstalledAppsContext.Provider value={value}>
      {children}
      <SetupSheet state={sheet} dispatch={sheetEvent} />
    </InstalledAppsContext.Provider>
  )
}
