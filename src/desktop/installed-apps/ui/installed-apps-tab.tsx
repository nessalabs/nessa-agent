import { Input } from "@nessa-ui/react/input"
import {
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
} from "react"
import type { AppReview, AppServerRuntime, InstalledApp } from "@nessa/client"
import {
  canInstallApps,
  confirmAppInstall,
  handInstalledAppCredential,
  installedAppGrants,
  installedAppHasCredential,
  keepOnlyInstalledApps,
  onInstalledAppsChanged,
  openInstalledApp,
  placeInstalledApp,
  removeInstalledApp,
  runningInstalledApps,
  setInstalledAppGrant,
  stopInstalledApp,
  type DesktopGrant,
  type HostAppPackage,
  type InstalledAppGrants,
} from "../../../host"
import {
  Choice,
  Group,
  ItemRow,
  RowAction,
  Toggle,
} from "../../settings/ui/settings-controls"
import {
  refusalWords,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import type { OutsideKeysGateway } from "../adapters/outside-keys-gateway"
import { OutsideApps } from "./outside-apps"

/**
 * Settings › Workspace › Apps: one row per installed app, with its tile, its
 * name and Open, and one row to make a new app.
 *
 * ```text
 * New app {id} ── apps.starter ──▶ native Install/Cancel (host, names the digest)
 *     Cancel ──▶ nothing is sent, nothing kept
 *     Install ──▶ apps.install {package, reviewedDigest} ── gateway verifies again
 *         ──▶ host places its launcher (an app of its own, with its icon)
 *         ──▶ a dynamic app (it runs node or bun): apps.issueCredential ──▶ host keeps
 *             the credential in its launcher, for its own server to sign in with
 * Open ── apps.read ──▶ host verifies again, places, runs it (own process; a
 *         dynamic app's server is the one thing its page reaches) ── a dynamic
 *         app whose launcher holds no credential is issued one first
 * Stop ── host ends it, and apps.stop ends the chats it left running
 * Uninstall ── Stop, apps.uninstall (its chats go too), launcher removed
 * Notifications / Tray switch ── host writes the app's grants.json ── its own
 *     host takes back what it had up at once (shown only for what it asks for)
 * each list read ── host keeps only the listed apps' launchers; each app's
 *     chats, counted by the gateway, are said under its name
 * ```
 *
 * The gateway is the one authority on what is installed; the host on which
 * apps are running. This tab only asks them and shows their answers.
 */
interface InstalledAppsContextValue {
  readonly gateway: InstalledAppsGateway | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  /** Whether this host can place an installed app: the desktop app, unless composition says. */
  readonly installable: boolean
  /** A fresh request id per change, so a retried change is the same one. */
  readonly requestId: () => string
}

const InstalledAppsContext = createContext<InstalledAppsContextValue>({
  gateway: undefined,
  outsideKeys: undefined,
  installable: false,
  requestId: () => crypto.randomUUID(),
})

export function InstalledAppsProvider({
  gateway,
  outsideKeys,
  requestId,
  installable,
  children,
}: {
  gateway: InstalledAppsGateway | undefined
  outsideKeys?: OutsideKeysGateway
  requestId?: () => string
  installable?: boolean
  children: ReactNode
}) {
  return (
    <InstalledAppsContext.Provider
      value={{
        gateway,
        outsideKeys,
        installable: installable ?? canInstallApps(),
        requestId: requestId ?? (() => crypto.randomUUID()),
      }}
    >
      {children}
    </InstalledAppsContext.Provider>
  )
}

/**
 * Installs an HTML page a chat published as a static app of its own, through
 * the same steps as New app: the gateway's starter, the system's dialog naming
 * the digest, install, the launcher placed, then opened. Answers whether it
 * was installed; Cancel is false. `undefined` where apps cannot be installed:
 * no gateway, or no desktop host to place them.
 */
export function useInstallPage():
  ((appId: string, page: string) => Promise<boolean>) | undefined {
  const { gateway, installable, requestId } = useContext(InstalledAppsContext)
  if (!gateway || !installable) return undefined
  return async (appId, page) => {
    const { package: pkg, review } = await gateway.pageStarter(appId, "1.0.0", page)
    if (!(await confirmAppInstall(review, pkg))) return false
    await gateway.install(pkg, review.digest, requestId())
    await stopInstalledApp(review.appId)
    await placeInstalledApp(review.appId, pkg, review.digest)
    await openInstalledApp(review.appId, pkg, review.digest)
    return true
  }
}

type Listing =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "ready"; readonly apps: readonly InstalledApp[] }

/** What a new app is: a page, or a page with a server that runtime runs. */
type Kind = "page" | AppServerRuntime

const KINDS: readonly { id: Kind; label: string }[] = [
  { id: "page", label: "Page" },
  { id: "node", label: "Node server" },
  { id: "bun", label: "Bun server" },
]

/** Whether `review`'s app runs a server that signs in to Nessa. */
function signsIn(review: AppReview): boolean {
  return review.server !== undefined && review.requestedCapabilities.length > 0
}

/** What happened last, said under the list. */
type Said = { readonly tone: "problem"; readonly words: string }

export function InstalledAppsTab() {
  const { gateway, outsideKeys, requestId } = useContext(InstalledAppsContext)
  const [listing, setListing] = useState<Listing>({ kind: "reading" })
  const [running, setRunning] = useState<readonly string[]>([])
  const [busy, setBusy] = useState<string>()
  const [said, setSaid] = useState<Said>()
  const [retry, setRetry] = useState(0)
  // Each change that finished, so an app's grants are read again after it.
  const [settled, setSettled] = useState(0)
  const [draft, setDraft] = useState("")
  const [kind, setKind] = useState<Kind>("page")
  const saidId = useId()
  const revision = useRef(0)
  // Changes started here, so a list read before one started is never used
  // to remove launchers. A read a change starts comes after its gateway step.
  const changes = useRef(0)

  useEffect(() => {
    if (!gateway) return
    const current = ++revision.current
    const since = changes.current
    setListing({ kind: "reading" })
    gateway.installed().then(
      (apps) => {
        if (current !== revision.current) return
        setListing({ kind: "ready", apps })
        // A launcher the gateway no longer lists goes: an uninstall that
        // failed halfway, or one made from another client.
        if (since === changes.current)
          void keepOnlyInstalledApps(apps.map((app) => app.appId)).catch(() => undefined)
      },
      () => {
        if (current === revision.current) setListing({ kind: "unread" })
      },
    )
    return () => {
      revision.current += 1
    }
  }, [gateway, retry])

  useEffect(() => {
    let live = true
    const refresh = () =>
      void runningInstalledApps().then((ids) => {
        if (live) setRunning(ids)
      })
    refresh()
    const stop = onInstalledAppsChanged(refresh)
    return () => {
      live = false
      void stop.then((unlisten) => unlisten())
    }
  }, [])

  const reread = () => setRetry((value) => value + 1)
  const run = async (key: string, work: () => Promise<void>) => {
    if (busy) return
    setBusy(key)
    setSaid(undefined)
    changes.current += 1
    try {
      await work()
    } catch (cause) {
      setSaid({ tone: "problem", words: refusalWords(cause) })
    } finally {
      setBusy(undefined)
      setSettled((value) => value + 1)
    }
  }

  // Made from the starter and installed in one step: the system's own
  // dialog, which names the package's digest, is the review.
  const create = () =>
    run("create", async () => {
      if (!gateway) return
      const { package: pkg, review } = await gateway.starter(
        draft.trim(),
        "1.0.0",
        kind === "page" ? undefined : kind,
      )
      if (!(await confirmAppInstall(review, pkg))) return
      try {
        await gateway.install(pkg, review.digest, requestId())
      } finally {
        reread()
      }
      // Installed again over an app that is open, it stops: issuing ends
      // the credential its server holds.
      await stopInstalledApp(review.appId)
      setDraft("")
      // Its launcher: an app of its own in Applications or the menu.
      await placeInstalledApp(review.appId, pkg, review.digest)
      if (signsIn(review) && (await mayRun(review.appId)))
        await handCredential(review.appId, pkg, review.digest)
    })

  // The credential goes from the gateway to the app's launcher and nowhere
  // else; issuing again ends the one before. An app opened from the Dock or
  // menu while this ran started with the one issuing ended, so it starts
  // again. An app's host reads the credential only once it holds its running
  // lock, so one not running when asked after the hand reads the new one.
  const handCredential = async (appId: string, pkg: HostAppPackage, digest: string) => {
    if (!gateway) return
    const issued = await gateway.issueCredential(appId, requestId())
    await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
    if ((await runningInstalledApps()).includes(appId)) {
      await stopInstalledApp(appId)
      await openInstalledApp(appId, pkg, digest)
    }
  }

  // A credential is handed only to a program this computer lets run: the
  // host refuses one otherwise, and says which apps it lets run.
  const mayRun = async (appId: string) =>
    (await installedAppGrants(appId)).granted.includes("localCode")

  // A switch answered by the host. Letting an app run its own program asks
  // first (the host's own dialog), then hands it a credential; stopping it
  // ends every credential the app was issued.
  // Turning it off takes the credentials back even when the host's step
  // failed: a revoke the host could not record is still a revoke.
  const turnGrant = async (appId: string, request: DesktopGrant, on: boolean) => {
    if (request === "localCode" && !on && gateway) {
      const turned = await setInstalledAppGrant(appId, request, on).then(
        () => undefined,
        (cause: unknown) => cause,
      )
      const revoked = await gateway.revokeCredentials(appId, requestId()).then(
        () => undefined,
        (cause: unknown) => cause,
      )
      const failed = turned ?? revoked
      if (failed !== undefined) throw failed
      return
    }
    const view = await setInstalledAppGrant(appId, request, on)
    if (request === "localCode" && on && gateway && view.granted.includes("localCode")) {
      const { package: pkg, review } = await gateway.read(appId)
      if (signsIn(review)) await handCredential(appId, pkg, review.digest)
    }
  }

  const open = (appId: string) =>
    run(`open:${appId}`, async () => {
      if (!gateway) return
      const { package: pkg, review } = await gateway.read(appId)
      await placeInstalledApp(appId, pkg, review.digest)
      // One missing, or ending within a month, is issued again, but never
      // under a server that is running: issuing ends the one it signed in
      // with. The host is asked now, not the list drawn, since an app opened
      // from the Dock shows here only after a moment. It is renewed on the
      // Open after it stops.
      if (
        signsIn(review) &&
        (await mayRun(appId)) &&
        !(await installedAppHasCredential(appId)) &&
        !(await runningInstalledApps()).includes(appId)
      )
        await handCredential(appId, pkg, review.digest)
      await openInstalledApp(appId, pkg, review.digest)
    })

  // Stop ends the app and what it is doing: its window, and every chat it
  // started that is still running. The gateway is always asked: the count
  // shown may be older than a chat the app started since, or missing.
  const stop = (app: InstalledApp) =>
    run(`stop:${app.appId}`, async () => {
      await stopInstalledApp(app.appId)
      if (!gateway) return
      try {
        await gateway.stop(app.appId, requestId())
      } finally {
        reread()
      }
    })

  const uninstall = (appId: string) =>
    run(`uninstall:${appId}`, async () => {
      if (!gateway) return
      // The app stops first, so none runs from bytes the gateway removed,
      // and its launcher goes once the gateway has removed it.
      await stopInstalledApp(appId)
      try {
        await gateway.uninstall(appId, requestId())
      } finally {
        reread()
      }
      await removeInstalledApp(appId)
    })

  const ready = !!gateway && listing.kind === "ready"
  const apps = listing.kind === "ready" ? listing.apps : []
  const status = !gateway
    ? "Connect a gateway"
    : listing.kind === "reading"
      ? "Loading…"
      : listing.kind === "unread"
        ? "Couldn’t read your apps."
        : undefined

  return (
    <>
      <Group>
        {apps.length === 0 && (
          <ItemRow
            label={status ?? "No apps yet"}
            unavailable={!ready}
            control={
              listing.kind === "unread" ? (
                <RowAction onClick={reread}>Try again</RowAction>
              ) : undefined
            }
          />
        )}
        {apps.map((app) => {
          const open_ = running.includes(app.appId)
          const running_ = open_ || !!app.running
          return (
            <ItemRow
              key={app.appId}
              leading={<AppTile name={app.appId} />}
              label={app.appId}
              detail={chats(app)}
              data-installed-app={app.appId}
              data-installed-app-running={running_ ? "" : undefined}
              data-installed-app-chats={app.conversations?.toString()}
              data-installed-app-chats-running={app.running?.toString()}
              control={
                <span className="settings-installed-app-actions">
                  <AppGrants
                    appId={app.appId}
                    settled={settled}
                    busy={!!busy}
                    turn={(request, on) =>
                      void run(`grant:${app.appId}`, async () => {
                        await turnGrant(app.appId, request, on)
                      })
                    }
                  />
                  {running_ ? (
                    <RowAction
                      disabled={!!busy}
                      onClick={() => void stop(app)}
                      data-installed-app-stop={app.appId}
                    >
                      {busy === `stop:${app.appId}` ? "Stopping…" : "Stop"}
                    </RowAction>
                  ) : (
                    <RowAction
                      disabled={!!busy}
                      onClick={() => void open(app.appId)}
                      data-installed-app-open={app.appId}
                    >
                      {busy === `open:${app.appId}` ? "Opening…" : "Open"}
                    </RowAction>
                  )}
                  <RowAction
                    icon="delete"
                    disabled={!!busy}
                    onClick={() => void uninstall(app.appId)}
                    data-installed-app-uninstall={app.appId}
                  >
                    Uninstall
                  </RowAction>
                </span>
              }
            />
          )
        })}
        <ItemRow
          label={
            <Input
              className="settings-terminal-rule-field settings-new-app-field"
              type="text"
              aria-label="New app"
              placeholder="New app, such as my-notes"
              data-create-app-id=""
              disabled={!ready}
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return
                event.preventDefault()
                void create()
              }}
            />
          }
          setting="create-app"
          unavailable={!ready}
          control={
            <span className="settings-installed-app-actions">
              <Choice
                key="kind"
                label="Kind of app"
                value={kind}
                options={KINDS}
                onChange={setKind}
                data-create-app-kind=""
              />
              <RowAction
                disabled={!!busy || draft.trim() === ""}
                onClick={() => void create()}
                data-create-app=""
              >
                {busy === "create" ? "Creating…" : "Create"}
              </RowAction>
            </span>
          }
        />
        {said && (
          <p
            id={saidId}
            role="alert"
            className="settings-boat-note"
            data-installed-apps-said={said.tone}
          >
            {said.words}
          </p>
        )}
      </Group>
      <OutsideApps gateway={outsideKeys} requestId={requestId} />
    </>
  )
}

/** The chats an app started, in a few words; nothing when it has none. */
function chats(app: InstalledApp): string | undefined {
  const kept = app.conversations ?? 0
  if (kept === 0) return undefined
  const words = kept === 1 ? "1 chat" : `${kept} chats`
  return app.running ? `${words}, ${app.running} running` : words
}

/** An app's tile: its first letter until apps carry their own icon. */
function AppTile({ name }: { name: string }) {
  return (
    <span className="settings-app-tile" aria-hidden="true">
      {name.slice(0, 1).toUpperCase()}
    </span>
  )
}

const GRANT_LABELS: Record<DesktopGrant, string> = {
  localCode: "Runs its own program",
  notifications: "Notifications",
  tray: navigator.platform.startsWith("Mac") ? "Menu bar" : "Tray",
}

/**
 * The switches for what an app asks for on this computer, only those it asks
 * for. The host owns the answer; a switch shows it once the host has written
 * it, never ahead of it. A change runs as every other change on this tab
 * does: its failure is said, and the host's grants are read again after it.
 */
function AppGrants({
  appId,
  settled,
  busy,
  turn,
}: {
  appId: string
  settled: number
  busy: boolean
  turn: (request: DesktopGrant, on: boolean) => void
}) {
  const [grants, setGrants] = useState<InstalledAppGrants>()
  useEffect(() => {
    let live = true
    void installedAppGrants(appId).then(
      (read) => {
        if (live) setGrants(read)
      },
      () => undefined,
    )
    return () => {
      live = false
    }
  }, [appId, settled])
  if (!grants || grants.requested.length === 0) return null
  return (
    <span className="settings-installed-app-grants" data-installed-app-grants={appId}>
      {grants.requested.map((request) => (
        <span key={request} className="settings-installed-app-grant">
          <Toggle
            label={GRANT_LABELS[request]}
            checked={grants.granted.includes(request)}
            disabled={busy}
            onChange={(on) => turn(request, on)}
          />
          <span aria-hidden="true">{GRANT_LABELS[request]}</span>
        </span>
      ))}
    </span>
  )
}
