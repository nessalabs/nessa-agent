import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { InstalledApp } from "@nessa/client"
import {
  onInstalledAppsChanged,
  removeInstalledApp,
  runningInstalledApps,
  setInstalledAppGrant,
  stopInstalledApp,
  type DesktopGrant,
} from "../../../host"
import {
  refusalWords,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import {
  appSignsIn,
  handAppCredential,
  openStandaloneApp,
} from "../adapters/open-standalone-app"
import {
  appChangesAfter,
  noAppChanges,
  type AppChange,
  type AppChanges,
  type AppChangesEvent,
} from "../model/app-changes"
import { InstalledAppsContext } from "./installed-apps-context"

export interface AppChangesHeld {
  readonly state: AppChanges
  readonly isRunning: (app: InstalledApp) => boolean
  readonly dismiss: () => void
  readonly open: (appId: string) => void
  readonly stop: (appId: string) => void
  readonly pin: (appId: string, sidebar: boolean) => void
  readonly turnGrant: (appId: string, request: DesktopGrant, on: boolean) => void
  readonly uninstall: (appId: string) => void
}

async function failureOf(work: Promise<unknown>): Promise<unknown> {
  return work.then(
    () => undefined,
    (cause: unknown) => cause,
  )
}

async function changeGrant(
  gateway: InstalledAppsGateway,
  requestId: () => string,
  appId: string,
  request: DesktopGrant,
  on: boolean,
): Promise<void> {
  if (request === "localCode" && !on) {
    const turned = await failureOf(setInstalledAppGrant(appId, request, on))
    const revoked = await failureOf(gateway.revokeCredentials(appId, requestId()))
    const failed = turned ?? revoked
    if (failed !== undefined) throw failed
    return
  }
  const view = await setInstalledAppGrant(appId, request, on)
  if (request !== "localCode" || !view.granted.includes("localCode")) return
  const { package: pkg, review } = await gateway.read(appId)
  if (appSignsIn(review))
    await handAppCredential(gateway, appId, pkg, review.digest, requestId)
}

function useRunningApps(): readonly string[] {
  const [running, setRunning] = useState<readonly string[]>([])
  useEffect(() => {
    let live = true
    const read = () =>
      void runningInstalledApps().then((ids) => {
        if (live) setRunning(ids)
      })
    read()
    const listening = onInstalledAppsChanged(read)
    return () => {
      live = false
      void listening.then((stop) => stop())
    }
  }, [])
  return running
}

export function useAppChanges(): AppChangesHeld {
  const { gateway, requestId, listing, refresh, markChanged, setMounted } =
    useContext(InstalledAppsContext)
  const [state, setState] = useState(noAppChanges)
  const held = useRef(state)
  const windows = useRunningApps()

  const send = useCallback((event: AppChangesEvent) => {
    held.current = appChangesAfter(held.current, event)
    setState(held.current)
  }, [])

  useLayoutEffect(() => () => send({ type: "replaced" }), [gateway, send])

  const listedAtFirst = useRef(listing.kind !== "reading")
  useEffect(() => {
    if (listedAtFirst.current) refresh()
  }, [refresh])

  return useMemo(() => {
    const run = async (
      appId: string,
      change: AppChange,
      work: (gateway: InstalledAppsGateway) => Promise<unknown>,
    ) => {
      if (!gateway || held.current.running !== undefined) return
      send({ type: "ask", appId, change })
      const seq = held.current.asked
      markChanged()
      const failed = await failureOf(work(gateway))
      send({
        type: "ended",
        seq,
        ...(failed === undefined ? {} : { words: refusalWords(failed) }),
      })
    }
    return {
      state,
      isRunning: (app) => windows.includes(app.appId) || !!app.running,
      dismiss: () => send({ type: "dismiss" }),
      open: (appId) =>
        void run(appId, "open", (from) => openStandaloneApp(from, appId, requestId)),
      stop: (appId) =>
        void run(appId, "stop", async (from) => {
          await stopInstalledApp(appId)
          await from.stop(appId, requestId()).finally(refresh)
        }),
      pin: (appId, sidebar) => void run(appId, "pin", () => setMounted(appId, sidebar)),
      turnGrant: (appId, request, on) =>
        void run(appId, "grant", (from) =>
          changeGrant(from, requestId, appId, request, on),
        ),
      uninstall: (appId) =>
        void run(appId, "uninstall", async (from) => {
          await stopInstalledApp(appId)
          await from.uninstall(appId, requestId()).finally(refresh)
          await removeInstalledApp(appId)
        }),
    }
  }, [gateway, markChanged, refresh, requestId, send, setMounted, state, windows])
}
