import type { HostKind } from "../../host/features"
import { useMotionInEffect } from "../adapters/motion-preference"
import { useThemeOnDocument } from "../adapters/theme-preference"
import { useWebviewMenu } from "../adapters/use-webview-menu"
import { useWindowTooltips } from "../adapters/use-window-tooltips"
import { useDriftInEffect } from "../adapters/window-preferences"
import { useWindowZoomInEffect } from "../adapters/window-zoom"
import { useWorkspaceLayoutPreference } from "../adapters/workspace-layout-preference"
import { SettingsHost, useSettingsOpening } from "../settings"
import { Suspense, useContext, useEffect, useMemo, type ReactNode } from "react"
import { loadDevicesView, PhoneRequestNotices, useWaitingPhoneCount } from "../devices"
import { loadGithubIssuesView } from "../github-issues"
import { Toaster } from "../toasts"
import {
  loadIssuesLayout,
  useAppPlaces,
  useNeedsYouLink,
  usePagesInProjects,
} from "../issues"
import { lazySurface, SurfaceBoundary } from "../lazy/lazy-surface"
import { everySurface, preloadInTurn } from "../lazy/surface-registry"
import { composerEditorSurface } from "./composer-editor-surface"
import {
  DecisionAnswersProvider,
  DecisionsHost,
  PlaceAttentionProvider,
  PlaceContentProvider,
  SessionsInSidebar,
  ThreeColumns,
  WorkspaceFirstLaunch,
  useActiveWorkspace,
  useDecisionsOpening,
} from "../workspace"
import { useWorkspaceSelector } from "../workspace/adapters/store/hooks"
import { selectFailure } from "../workspace/adapters/store/selectors"
import type { ShownApp } from "../workspace/ui/app-content"
import { startupFailureCode } from "../workspace/ui/startup-failure"
import { ShareHost, SharedWithYouPage, SharedWithYouRow } from "../shares"
import { HandoffsRow, loadHandoffsPage } from "../handovers"
import { LibraryRow, loadLibraryPage } from "../library"
import { LibraryPlace } from "../publish"
import { KeepsPicks } from "../installed-apps/ui/keeps-picks"
import { paneViews } from "../installed-apps/model/app-views"
import { AppTabsContext } from "../installed-apps/ui/app-tabs-context"
import { useChatCommands } from "../installed-apps/ui/use-chat-commands"
import { ChatCommandsProvider } from "../workspace/ui/chat-commands"
import { InstalledAppsContext } from "../installed-apps/ui/installed-apps-context"
import { MountedAppRows } from "../installed-apps/ui/mounted-app-rows"
import { ConnectingSplash, useConnecting } from "./connecting-splash"
import { StartupFallback } from "./startup-fallback"

export const devicesView = lazySurface("Devices", loadDevicesView)
export const githubIssuesView = lazySurface("GitHub Issues", loadGithubIssuesView)
export const issuesLayout = lazySurface("Issues", loadIssuesLayout)
export const libraryPage = lazySurface("Library", loadLibraryPage)
export const handoffsPage = lazySurface("Handoffs", loadHandoffsPage)
export const mountedAppPage = lazySurface(
  "App",
  () => import("../installed-apps/ui/mounted-app-page"),
)

const preloadAfterMs = 1500

function usePreloadedSurfaces() {
  useEffect(() => {
    const timer = window.setTimeout(
      () => void preloadInTurn([composerEditorSurface, ...everySurface()]),
      preloadAfterMs,
    )
    return () => window.clearTimeout(timer)
  }, [])
}

/** What each of the sidebar's places shows (`workspace/ui/chrome/sidebar-view.tsx`). */
const placeViews = {
  handoffs: (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <handoffsPage.Surface />
      </Suspense>
    </SurfaceBoundary>
  ),
  devices: (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <devicesView.Surface />
      </Suspense>
    </SurfaceBoundary>
  ),
  github: (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <githubIssuesView.Surface />
      </Suspense>
    </SurfaceBoundary>
  ),
  shared: <SharedWithYouPage />,
  library: (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <LibraryPlace>
          <libraryPage.Surface />
        </LibraryPlace>
      </Suspense>
    </SurfaceBoundary>
  ),
}

const renderMountedApp = (shown: ShownApp) => {
  const at = shown.place === "focus" ? "" : (shown.at ?? "")
  const key = `${shown.place}:${shown.appId}:${shown.view ?? ""}:${at}:${shown.tab ?? ""}:${shown.sessionId ?? ""}`
  const surface = (
    <SurfaceBoundary key={key} place="inline">
      <Suspense fallback={null}>
        <mountedAppPage.Surface {...shown} />
      </Suspense>
    </SurfaceBoundary>
  )
  return shown.place === "pane" && shown.view !== undefined ? (
    <KeepsPicks key={key} appId={shown.appId} view={shown.view}>
      {surface}
    </KeepsPicks>
  ) : (
    surface
  )
}

/** What the whole window reads: answers to decisions, and what is shared. */
function WindowProviders({ children }: { children: ReactNode }) {
  return (
    <DecisionAnswersProvider>
      <ShareHost>{children}</ShareHost>
    </DecisionAnswersProvider>
  )
}

/** The rows features add to the top of the Tasks sidebar. */
const sidebarRows = (
  <>
    <HandoffsRow />
    <SharedWithYouRow />
    <LibraryRow />
    <MountedAppRows />
  </>
)

function PlacesAttention({ children }: { children: ReactNode }) {
  const devices = useWaitingPhoneCount()
  const attention = useMemo(() => (devices > 0 ? { devices } : {}), [devices])
  return <PlaceAttentionProvider attention={attention}>{children}</PlaceAttentionProvider>
}

/**
 * The window: the workspace in the layout chosen in Settings › Workspace ›
 * Layout — three columns, sessions in the sidebar, or Issues — and Settings and
 * Decisions, which open over whichever it is.
 *
 * `inspectable` is a development build: the webview's own right-click menu,
 * kept off the window otherwise, stays on ⌥-right-click for Inspect Element.
 */
export function DesktopWindow({
  inspectable,
  ...props
}: {
  hostKind: HostKind
  browserSurface: boolean
  inspectable: boolean
}) {
  const [layout] = useWorkspaceLayoutPreference()
  usePreloadedSurfaces()
  // One tooltip for the whole window, in its own glass.
  useWindowTooltips()
  // Right-clicks open the window's menus or none: the webview's only on text.
  useWebviewMenu({ inspectable })
  // The theme on the root too, for the menus and pickers that portal outside every surface.
  useThemeOnDocument()
  // The motion chosen in Settings, or the system's, on the root for everything that moves.
  useMotionInEffect()
  useDriftInEffect()
  // The zoom chosen with ⌘=, ⌘- and ⌘0, applied by the host, and those keys.
  useWindowZoomInEffect()
  const settings = useSettingsOpening()
  const decisions = useDecisionsOpening()
  const startup = startupFailureCode(useWorkspaceSelector(selectFailure))
  const connecting = useConnecting()
  const activeWorkspace = useActiveWorkspace()
  const firstLaunch = activeWorkspace !== undefined && !activeWorkspace.chosen
  const { listing, mountedApps } = useContext(InstalledAppsContext)
  const mountedAppIds = useMemo(
    () => (listing.kind === "ready" ? mountedApps.map((app) => app.pluginId) : undefined),
    [listing.kind, mountedApps],
  )
  const appPaneViews = useMemo(
    () => (listing.kind === "ready" ? paneViews(listing.apps) : []),
    [listing],
  )
  const chatCommands = useChatCommands()
  const needsYouLink = useNeedsYouLink()
  const issues = layout === "issues"
  usePagesInProjects(issues)
  const appTabs = useAppPlaces(issues)
  return (
    <WindowProviders>
      <div
        className="desktop-window-under"
        inert={
          settings.open ||
          decisions.open ||
          startup !== null ||
          connecting ||
          firstLaunch ||
          undefined
        }
      >
        <AppTabsContext.Provider value={appTabs}>
          <PlacesAttention>
            <PlaceContentProvider
              views={placeViews}
              appView={renderMountedApp}
              paneViews={appPaneViews}
              mountedAppIds={mountedAppIds}
              rows={sidebarRows}
            >
              <ChatCommandsProvider commands={chatCommands}>
                {layout === "sidebar" ? (
                  <SessionsInSidebar {...props} />
                ) : layout === "issues" ? (
                  <SurfaceBoundary place="inline">
                    <Suspense fallback={null}>
                      <issuesLayout.Surface {...props} />
                    </Suspense>
                  </SurfaceBoundary>
                ) : (
                  <ThreeColumns {...props} />
                )}
              </ChatCommandsProvider>
            </PlaceContentProvider>
          </PlacesAttention>
        </AppTabsContext.Provider>
      </div>
      <SettingsHost
        {...props}
        open={settings.open && startup === null && !connecting && !firstLaunch}
        {...settings.at}
        onClose={settings.close}
      />
      <DecisionsHost
        open={
          decisions.open &&
          !settings.open &&
          startup === null &&
          !connecting &&
          !firstLaunch
        }
        on={decisions.on}
        onClose={decisions.close}
        title={issues ? "Needs you" : "Decisions"}
        issueLink={issues ? needsYouLink : undefined}
      />
      {startup === null && !connecting && !firstLaunch ? (
        <PhoneRequestNotices
          host={props.hostKind}
          surface={props.browserSurface ? "browser" : "window"}
        />
      ) : null}
      <Toaster />
      {startup === null && firstLaunch ? (
        <div inert={connecting || undefined}>
          <WorkspaceFirstLaunch />
        </div>
      ) : null}
      <ConnectingSplash connecting={connecting} />
      <StartupFallback />
    </WindowProviders>
  )
}
