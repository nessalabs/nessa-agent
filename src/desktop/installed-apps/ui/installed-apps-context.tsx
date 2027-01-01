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
import {
  type PluginPackage,
  type PluginReview,
  type InstalledPlugin,
} from "@nessa/client/internal"
import {
  acceptAppSetup,
  canInstallApps,
  installedAppGrants,
  keepOnlyInstalledApps,
  type HostAppPackage,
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
import {
  unownedAppChanges,
  useAppChangesOwner,
  type AppChangesOwner,
} from "./use-app-changes-owner"

export const setupSheetSurface = lazySurface("App setup", () => import("./setup-sheet"))

export type InstalledAppsListing =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "ready"; readonly apps: readonly InstalledPlugin[] }

export interface InstalledAppsContextValue {
  readonly gateway: InstalledAppsGateway | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  readonly sandbox: SandboxOrigin | undefined
  readonly appSessions: AppSessions | undefined
  readonly pickedCommands: PickedCommands
  readonly installable: boolean
  readonly chooseAppFolder?: ChooseAppFolder
  readonly requestId: () => string
  readonly listing: InstalledAppsListing
  readonly mountedApps: readonly InstalledPlugin[]
  readonly refresh: () => void
  readonly setMounted: (
    appId: string,
    sidebar: boolean,
  ) => Promise<InstalledPlugin | undefined>
  readonly setUp: (
    from: InstalledAppsGateway,
    pkg: PluginPackage,
    review: PluginReview,
  ) => Promise<boolean>
  readonly update: (from: InstalledAppsGateway, pkg: PluginPackage) => Promise<boolean>
  readonly showSheetIn: (layer: HTMLElement | null) => void
  readonly changes: AppChangesOwner
}

export type ChooseAppFolder = () => Promise<HostAppPackage | null>

const readingApps: InstalledAppsListing = { kind: "reading" }
const noApps: InstalledAppsListing = { kind: "ready", apps: [] }

export const InstalledAppsContext = createContext<InstalledAppsContextValue>({
  gateway: undefined,
  outsideKeys: undefined,
  sandbox: undefined,
  appSessions: undefined,
  pickedCommands: pickedCommands(),
  installable: false,
  requestId: () => crypto.randomUUID(),
  listing: noApps,
  mountedApps: [],
  refresh: () => {},
  setMounted: async () => undefined,
  setUp: async () => false,
  update: async () => false,
  showSheetIn: () => {},
  changes: unownedAppChanges,
})

async function placeHere(
  review: PluginReview,
  pkg: PluginPackage,
  computer: () => Promise<readonly string[]>,
  live: () => boolean,
): Promise<boolean> {
  if (asksForSidebar(review.views) && review.desktop.length === 0) return live()
  try {
    const accepted = await computer()
    if (!live()) return false
    await acceptAppSetup(review, pkg, accepted)
    return true
  } catch (cause) {
    throw new AppNotPlacedError(review.pluginId, cause)
  }
}

async function asksThisComputer(
  gateway: InstalledAppsGateway,
  appId: string,
): Promise<boolean> {
  if ((await installedAppGrants(appId)).requested.length === 0) return false
  return (await gateway.read(appId)).review.desktop.length > 0
}

async function appsOfTheirOwn(
  gateway: InstalledAppsGateway,
  apps: readonly InstalledPlugin[],
): Promise<readonly string[]> {
  const own = await Promise.all(
    apps.map(
      (app) =>
        !asksForSidebar(app.views) ||
        asksThisComputer(gateway, app.pluginId).catch(() => true),
    ),
  )
  return apps.filter((_, index) => own[index]).map((app) => app.pluginId)
}

export function InstalledAppsProvider({
  gateway,
  outsideKeys,
  sandbox,
  appSessions,
  requestId,
  installable,
  chooseAppFolder,
  children,
}: {
  gateway: InstalledAppsGateway | undefined
  outsideKeys?: OutsideKeysGateway
  sandbox?: SandboxOrigin
  appSessions?: AppSessions
  requestId?: () => string
  installable?: boolean
  chooseAppFolder?: ChooseAppFolder
  children: ReactNode
}) {
  const canInstall = installable ?? canInstallApps()
  const [read, setRead] = useState<{
    readonly from: InstalledAppsGateway | undefined
    readonly listing: InstalledAppsListing
  }>({ from: undefined, listing: noApps })
  const listing =
    gateway === undefined ? noApps : read.from === gateway ? read.listing : readingApps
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
        setRead({ from: gateway, listing: { kind: "ready", apps } })
        if (canInstall) {
          void appsOfTheirOwn(gateway, apps)
            .then((own) => {
              if (current === revision.current && since === changes.current)
                return keepOnlyInstalledApps(own)
            })
            .catch(() => undefined)
        }
      })
      .catch(() => {
        if (current !== revision.current) return
        setRead((prev) =>
          prev.from === gateway && prev.listing.kind === "ready"
            ? prev
            : { from: gateway, listing: { kind: "unread" } },
        )
      })
    return () => {
      revision.current += 1
    }
  }, [gateway, nonce, canInstall])

  const setMounted = useCallback(
    async (appId: string, sidebar: boolean): Promise<InstalledPlugin | undefined> => {
      const targetGateway = gatewayRef.current
      if (!targetGateway) return undefined
      const epoch = (mountEpoch.current.get(appId) ?? 0) + 1
      mountEpoch.current.set(appId, epoch)
      changes.current += 1
      const overtaken = () =>
        !mountedRef.current ||
        gatewayRef.current !== targetGateway ||
        mountEpoch.current.get(appId) !== epoch
      const updated = await targetGateway
        .setMounted(appId, sidebar, makeRequestId())
        .catch((cause: unknown) => {
          if (overtaken()) return undefined
          throw cause
        })
      if (!updated || overtaken()) return undefined
      changes.current += 1
      revision.current += 1
      setRead((prev) =>
        prev.from === targetGateway && prev.listing.kind === "ready"
          ? {
              from: prev.from,
              listing: {
                kind: "ready",
                apps: prev.listing.apps.map((entry) =>
                  entry.pluginId === appId
                    ? { ...entry, mountedSidebar: updated.mountedSidebar }
                    : entry,
                ),
              },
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
    (from: InstalledAppsGateway, review: PluginReview, off?: readonly string[]) =>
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
          appId: review.pluginId,
          digest: review.digest,
          capabilities: review.requestedCapabilities,
          desktop: review.desktop,
          trust: review.trust,
          tools: review.tools,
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
      pkg: PluginPackage,
      review: PluginReview,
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
        return await placeHere(
          review,
          pkg,
          async () => answer.computer,
          () => gatewayRef.current === from,
        )
      } finally {
        refresh()
      }
    },
    [ask, canInstall, makeRequestId, refresh],
  )

  const updates = useRef<{
    readonly of: InstalledAppsGateway | undefined
    readonly last: Promise<unknown>
  }>({ of: undefined, last: Promise.resolve() })
  const updateNow = useCallback(
    async (from: InstalledAppsGateway, pkg: PluginPackage): Promise<boolean> => {
      const live = () => gatewayRef.current === from
      if (!live() || !canInstall) return false
      changes.current += 1
      try {
        const checked = await from.update(pkg, makeRequestId())
        if (!live()) return false
        if (checked.kind === "updated")
          return await placeHere(
            checked.review,
            pkg,
            async () =>
              (await installedAppGrants(checked.review.pluginId)).granted.filter((name) =>
                checked.review.desktop.includes(name),
              ),
            live,
          )
        const computer = await installedAppGrants(checked.review.pluginId)
        const answer = await ask(from, checked.review, offBeforeUpdate(checked, computer))
        if (!answer) return false
        changes.current += 1
        const approved = await from.update(pkg, makeRequestId(), {
          reviewedDigest: checked.review.digest,
          turnedOff: answer.turnedOff,
        })
        if (approved.kind !== "updated") return false
        return await placeHere(approved.review, pkg, async () => answer.computer, live)
      } finally {
        refresh()
      }
    },
    [ask, canInstall, makeRequestId, refresh],
  )
  const update = useCallback(
    (from: InstalledAppsGateway, pkg: PluginPackage): Promise<boolean> => {
      const { of, last } = updates.current
      const run = (of === gateway ? last : Promise.resolve()).then(() =>
        updateNow(from, pkg),
      )
      updates.current = { of: gateway, last: run.catch(() => undefined) }
      return run
    },
    [gateway, updateNow],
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

  const appChanges = useAppChangesOwner(gateway, markChanged)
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
      ...(chooseAppFolder ? { chooseAppFolder } : {}),
      requestId: makeRequestId,
      listing,
      mountedApps,
      refresh,
      setMounted,
      setUp,
      update,
      showSheetIn,
      changes: appChanges,
    }),
    [
      gateway,
      outsideKeys,
      sandbox,
      appSessions,
      picks,
      canInstall,
      chooseAppFolder,
      makeRequestId,
      listing,
      mountedApps,
      refresh,
      setMounted,
      setUp,
      update,
      showSheetIn,
      appChanges,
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
