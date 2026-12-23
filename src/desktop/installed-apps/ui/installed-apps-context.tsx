import {
  Suspense,
  createContext,
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { type AppPackage, type AppReview, type InstalledApp } from "@nessa/client"
import {
  acceptAppSetup,
  canInstallApps,
  installedAppGrants,
  keepOnlyInstalledApps,
} from "../../../host"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import {
  closedSheet,
  offBeforeUpdate,
  setupIsLive,
  setupAnswer,
  sheetReducer,
  type SetupAnswer,
  type SheetEvent,
} from "../model/setup-sheet"
import { asksForSidebar } from "../model/app-views"
import {
  giveKeyboardBack,
  watchFramesEntered,
} from "../../widgets/app/adapters/dom/frame-focus"
import type { SandboxOrigin } from "../../widgets/app/application/ports"
import {
  AppNotPlacedError,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import type { OutsideKeysGateway } from "../adapters/outside-keys-gateway"
import type { AppSessions } from "../adapters/app-sessions"
import { pickedCommands, type PickedCommands } from "../adapters/picked-commands"

export const setupSheetSurface = lazySurface("App setup", () => import("./setup-sheet"))

export type InstalledAppsListing =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "ready"; readonly apps: readonly InstalledApp[] }

export interface InstalledAppsContextValue {
  readonly gateway: InstalledAppsGateway | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  readonly sandbox: SandboxOrigin | undefined
  readonly appSessions: AppSessions | undefined
  readonly pickedCommands: PickedCommands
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
  readonly setUp: (
    from: InstalledAppsGateway,
    pkg: AppPackage,
    review: AppReview,
  ) => Promise<boolean>
  readonly update: (from: InstalledAppsGateway, pkg: AppPackage) => Promise<boolean>
  readonly showSheetIn: (layer: HTMLElement | null) => void
}

export const InstalledAppsContext = createContext<InstalledAppsContextValue>({
  gateway: undefined,
  outsideKeys: undefined,
  sandbox: undefined,
  appSessions: undefined,
  pickedCommands: pickedCommands(),
  installable: false,
  requestId: () => crypto.randomUUID(),
  listing: { kind: "ready", apps: [] },
  mountedApps: [],
  refresh: () => {},
  markChanged: () => {},
  setMounted: async () => undefined,
  setUp: async () => false,
  update: async () => false,
  showSheetIn: () => {},
})

async function placeHere(
  review: AppReview,
  pkg: AppPackage,
  computer: () => Promise<readonly string[]>,
): Promise<void> {
  try {
    await acceptAppSetup(review, pkg, await computer())
  } catch (cause) {
    throw new AppNotPlacedError(review.appId, cause)
  }
}

export function InstalledAppsProvider({
  gateway,
  outsideKeys,
  sandbox,
  appSessions,
  requestId,
  installable,
  children,
}: {
  gateway: InstalledAppsGateway | undefined
  outsideKeys?: OutsideKeysGateway
  sandbox?: SandboxOrigin
  appSessions?: AppSessions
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
  const nextSeq = useRef(0)
  const opener = useRef<Element | null>(null)
  const pending = useRef<
    | {
        readonly seq: number
        readonly resolve: (answer: SetupAnswer | undefined) => void
      }
    | undefined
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
    (from: InstalledAppsGateway, review: AppReview, off?: readonly string[]) =>
      new Promise<SetupAnswer | undefined>((resolve) => {
        if (!mountedRef.current || gatewayRef.current !== from) {
          resolve(undefined)
          return
        }
        settle(undefined)
        if (sheetRef.current.kind !== "open") opener.current = document.activeElement
        nextSeq.current += 1
        const seq = nextSeq.current
        pending.current = { seq, resolve }
        const opened = {
          seq,
          appId: review.appId,
          digest: review.digest,
          capabilities: review.requestedCapabilities,
          desktop: review.desktop,
          trust: review.trust,
        }
        dispatchSheet(
          off === undefined
            ? {
                ...opened,
                type: "open",
                place: asksForSidebar(review.views) ? "sidebar" : undefined,
              }
            : { ...opened, type: "openUpdate", off },
        )
      }),
    [settle],
  )
  useEffect(
    () => () => {
      settle(undefined)
      sheetEvent({ type: "cancel" })
    },
    [gateway, settle, sheetEvent],
  )
  const returnFocus = useCallback(() => {
    const target = opener.current
    if (sheetRef.current.kind === "open") return
    if (target instanceof HTMLElement && target.isConnected) giveKeyboardBack(target)
  }, [])
  const [sheetLayer, showSheetIn] = useState<HTMLElement | null>(null)

  const setUp = useCallback(
    async (
      from: InstalledAppsGateway,
      pkg: AppPackage,
      review: AppReview,
    ): Promise<boolean> => {
      if (gatewayRef.current !== from || !canInstall) return false
      const answer = await ask(from, review)
      if (!answer) return false
      changes.current += 1
      try {
        const installed = await from.install(pkg, review.digest, makeRequestId(), {
          turnedOff: answer.turnedOff,
          mountedSidebar: answer.pin,
        })
        if (!setupIsLive(installed.setup)) return false
        await placeHere(review, pkg, async () => answer.computer)
      } finally {
        refresh()
      }
      return true
    },
    [ask, canInstall, makeRequestId, refresh],
  )

  const updates = useRef<Promise<unknown>>(Promise.resolve())
  const updateNow = useCallback(
    async (from: InstalledAppsGateway, pkg: AppPackage): Promise<boolean> => {
      if (gatewayRef.current !== from || !canInstall) return false
      changes.current += 1
      try {
        const checked = await from.update(pkg, makeRequestId())
        if (checked.kind === "updated") {
          await placeHere(checked.review, pkg, async () =>
            (await installedAppGrants(checked.review.appId)).granted.filter((name) =>
              checked.review.desktop.includes(name),
            ),
          )
          return true
        }
        const computer = await installedAppGrants(checked.review.appId)
        const answer = await ask(
          from,
          checked.review,
          offBeforeUpdate(
            { ...checked, requested: checked.review.requestedCapabilities },
            computer,
          ),
        )
        if (!answer) return false
        changes.current += 1
        const approved = await from.update(pkg, makeRequestId(), {
          reviewedDigest: checked.review.digest,
          turnedOff: answer.turnedOff,
        })
        if (approved.kind !== "updated") return false
        await placeHere(approved.review, pkg, async () => answer.computer)
        return true
      } finally {
        refresh()
      }
    },
    [ask, canInstall, makeRequestId, refresh],
  )
  const update = useCallback(
    (from: InstalledAppsGateway, pkg: AppPackage): Promise<boolean> => {
      const run = updates.current.then(() => updateNow(from, pkg))
      updates.current = run.catch(() => undefined)
      return run
    },
    [updateNow],
  )

  const picks = useMemo(() => ({ gateway, made: pickedCommands() }), [gateway]).made
  useEffect(() => {
    const acted = (event: Event) => {
      if (!(event instanceof KeyboardEvent && event.repeat)) picks.personActed()
    }
    window.addEventListener("pointerdown", acted, true)
    window.addEventListener("keydown", acted, true)
    const unwatch = watchFramesEntered(document, () => picks.personActed())
    return () => {
      unwatch()
      window.removeEventListener("pointerdown", acted, true)
      window.removeEventListener("keydown", acted, true)
    }
  }, [picks])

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
      appSessions,
      pickedCommands: picks,
      installable: canInstall,
      requestId: makeRequestId,
      listing,
      mountedApps,
      refresh,
      markChanged,
      setMounted,
      setUp,
      update,
      showSheetIn,
    }),
    [
      gateway,
      outsideKeys,
      sandbox,
      appSessions,
      picks,
      canInstall,
      makeRequestId,
      listing,
      mountedApps,
      refresh,
      markChanged,
      setMounted,
      setUp,
      update,
      showSheetIn,
    ],
  )

  return (
    <InstalledAppsContext.Provider value={value}>
      {children}
      {sheet.kind === "open" ? (
        <PortalContainerProvider
          key={sheetLayer ? "settings" : "window"}
          container={sheetLayer}
        >
          <SurfaceBoundary place="overlay" onClose={() => sheetEvent({ type: "cancel" })}>
            <Suspense fallback={null}>
              <setupSheetSurface.Surface
                state={sheet}
                dispatch={sheetEvent}
                onReturnFocus={returnFocus}
              />
            </Suspense>
          </SurfaceBoundary>
        </PortalContainerProvider>
      ) : null}
    </InstalledAppsContext.Provider>
  )
}
