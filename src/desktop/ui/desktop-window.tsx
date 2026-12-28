import type { HostKind } from "../../host/features"
import { useMotionInEffect } from "../adapters/motion-preference"
import { useThemeOnDocument } from "../adapters/theme-on-document"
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
  JoinOrganizationHost,
  PlaceAttentionProvider,
  PlaceContentProvider,
  SessionsInSidebar,
  ThreeColumns,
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
import type { WorkspaceFirstLaunchProps } from "../workspace/ui/workspace-first-launch"
const workspaceFirstLaunchSurface = lazySurface<WorkspaceFirstLaunchProps>(
  "First launch",
  () =>
    import("../workspace/ui/workspace-first-launch").then((module) => ({
      default: module.WorkspaceFirstLaunch,
    })),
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

function WindowProviders({ children }: { children: ReactNode }) {
  return (
    <DecisionAnswersProvider>
      <ShareHost>{children}</ShareHost>
    </DecisionAnswersProvider>
  )
}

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
  useWindowTooltips()
  useWebviewMenu({ inspectable })
  useThemeOnDocument()
  useMotionInEffect()
  useDriftInEffect()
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
        opened={settings.opened}
        onClose={settings.close}
      />
      <JoinOrganizationHost />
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
        title="Decisions"
        issueLink={issues ? needsYouLink : undefined}
        host={props.hostKind}
        surface={props.browserSurface ? "browser" : "window"}
      />
      <PhoneRequestNotices
        covered={startup !== null || connecting || firstLaunch}
        host={props.hostKind}
        surface={props.browserSurface ? "browser" : "window"}
      />
      <Toaster />
      {startup === null && firstLaunch ? (
        <div inert={connecting || undefined}>
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <workspaceFirstLaunchSurface.Surface />
            </Suspense>
          </SurfaceBoundary>
        </div>
      ) : null}
      <ConnectingSplash connecting={connecting} />
      <StartupFallback />
    </WindowProviders>
  )
}
