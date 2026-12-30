import {
  memo,
  useRef,
  type ComponentType,
  type CSSProperties,
  type ReactNode,
} from "react"
import type { UnknownAction } from "@reduxjs/toolkit"
import { EdgePeekStrip } from "../../../ui/edge-peek-strip"
import { ResizeEdge } from "../../../ui/resize-edge"
import { FlipScope, type SplitPanesSource } from "../../../split-panes"
import { EscapeScopesProvider } from "../../adapters/dom/widget-escape"
import { sessionListLimits, type ColumnLimits } from "../../model/window-fit"
import type { WindowArrangement } from "../../model/shown-window"
import { DesktopAmbient } from "../../../ui/ambient-light"
import { IconButton } from "../../../ui/icon-button"
import { WorkspaceTitlebar } from "../chrome/workspace-titlebar"
import { useInlineSize } from "../../adapters/dom/width"
import { PanelMaximize, PanelToggle, WorkspacePanel } from "../chrome/right-panel"
import { OverviewLayer } from "../overview/overview-layer"
import { PaneGrid } from "../panes/pane-grid"
import { SessionList } from "../session-list/session-list"
import { HandoverDialogHost } from "../handover/handover-dialog-host"
import { ShareDialogHost } from "../share/share-dialog-host"
import { ChannelSettingsHost } from "../channel-settings/channel-settings"
import { ChatViews } from "../chat-views/chat-views"
import type { RegionCommands } from "../../adapters/store/region-commands"
import { panelLanding, type LinkLanding } from "../../adapters/store/link-commands"
import type { PlaceInFront } from "../../adapters/store/window-places"
import { LinkPreviewHost } from "../link-preview/link-preview-host"
import { useLinkClicks } from "../link-preview/use-link-clicks"
import { NewChannelHost } from "../channel-creation/new-channel-host"
import { onPageView } from "../../model/sidebar-view"
import { ShareBoxHost } from "../../../publish"
import { PlaceView, SidebarViewProvider } from "../chrome/sidebar-view"
import { DeleteSessionHost } from "../session-row-actions"
import { OverviewQuietProvider } from "../source-list/overview-quiet"
import { SourceList } from "../source-list/source-list"
import {
  ListedChannelProvider,
  SidebarPeekProvider,
  WorkspaceFrameProvider,
} from "../workspace-frame"
import type { WorkspaceWindowModel } from "./use-workspace-window"
import { ColumnFit, FoldMark, ListMeasureHold } from "./column-paint"
import { ContentMark } from "./content-mark"
import { SwitcherHost } from "./switcher-host"
import "../chrome/chrome.css"
import "./layouts.css"

export interface SidebarRegion extends RegionCommands {
  readonly sidebar: {
    readonly variant: "channels" | "tree"
    readonly defaultWidth: number
    readonly limits: ColumnLimits
    readonly view?: ComponentType<{ open: boolean }>
  }
  readonly sessionList: boolean
  readonly arrangement: WindowArrangement
  readonly content?: ComponentType<{ panes: ReactNode }>
  readonly rightPanel?: boolean
  readonly showAgents?: () => UnknownAction
  readonly titlebarNewSession?: boolean
  readonly titlebarExtra?: ComponentType
  readonly activeChannel?: (state: unknown) => string | undefined
  readonly links?: LinkLanding
  readonly placeInFront?: PlaceInFront
}

export function WorkspaceLayout(model: WorkspaceWindowModel) {
  const {
    region,
    hostKind,
    browserSurface,
    theme,
    root,
    store,
    escapeScopes,
    frame,
    peek,
    shape,
    openColumns,
    splitPanes,
    sidebarView,
    trail,
    sidebarOpen,
    listOpen,
    listedChannel,
    sidebarWidth,
    listWidth,
    windowWidth,
    fullWidth,
    switcher,
    channelSettings,
    onToggleSidebar,
    onToggleSessionList,
    onRevealSidebar,
    onCloseSwitcher,
    onCloseChannelSettings,
    onPickSwitcher,
    onSidebarDragStart,
    onSidebarDragMove,
    onListDragStart,
    onListDragMove,
    panelOpen,
    panelMaximized,
    panelWidth,
    onTogglePanel,
    onTogglePanelMaximized,
    onNewSession,
    onPanelDragStart,
    onPanelDragMove,
  } = model
  const onPage = onPageView(sidebarView.state)
  const covered = panelMaximized && !onPage
  const extraShown = region.titlebarExtra !== undefined && !covered && !onPage
  const trailingShown = region.rightPanel !== false && !onPage
  const extraSlot = useRef<HTMLDivElement>(null)
  const extraWidth = useInlineSize(extraSlot, extraShown)
  const TitlebarView = region.titlebarExtra
  const links = region.links ?? panelLanding
  useLinkClicks(root, links)
  return (
    <OverviewQuietProvider store={store} root={root}>
      <WorkspaceFrameProvider value={frame}>
        <EscapeScopesProvider value={escapeScopes}>
          <ListedChannelProvider value={listedChannel}>
            <SidebarPeekProvider value={peek}>
              <SidebarViewProvider value={sidebarView}>
                <FlipScope shape={shape} columns={openColumns} root={root}>
                  <div
                    className="workspace-window"
                    data-host={hostKind}
                    data-surface={browserSurface ? "browser" : "window"}
                    data-desktop-theme={theme}
                    data-sidebar={sidebarOpen ? "open" : "closed"}
                    data-panel-maximized={panelMaximized || undefined}
                    data-titlebar-trailing={trailingShown || undefined}
                    style={
                      {
                        "--workspace-panel-width": `${panelWidth}px`,
                        "--workspace-titlebar-extra":
                          extraWidth > 0
                            ? `calc(${extraWidth}px + var(--desktop-gutter))`
                            : "0px",
                      } as CSSProperties
                    }
                  >
                    <DesktopAmbient />
                    <WorkspaceTitlebar>
                      <div className="workspace-titlebar-navigation">
                        {covered ? null : (
                          <IconButton
                            icon="sidebar"
                            label={`${sidebarOpen ? "Hide" : "Show"} Sidebar`}
                            shortcut={frame.shortcut("toggleSidebar")}
                            aria-expanded={sidebarOpen}
                            aria-controls="workspace-sidebar"
                            onClick={onToggleSidebar}
                          />
                        )}
                        {covered || onPage ? null : region.sessionList ? (
                          <IconButton
                            icon="sessionList"
                            label={`${listOpen ? "Hide" : "Show"} Chat List`}
                            shortcut={frame.shortcut("toggleSessionList")}
                            aria-expanded={listOpen}
                            onClick={onToggleSessionList}
                          />
                        ) : region.titlebarNewSession === false ? null : (
                          <IconButton
                            icon="newSession"
                            label="New chat"
                            shortcut={frame.shortcut("newSession")}
                            onClick={onNewSession}
                          />
                        )}
                        {covered ? null : (
                          <>
                            <IconButton
                              icon="back"
                              label="Go back"
                              shortcut={frame.shortcut("goBack")}
                              disabled={!trail.canGoBack}
                              onClick={() => trail.go("back")}
                            />
                            <IconButton
                              icon="forward"
                              label="Go forward"
                              shortcut={frame.shortcut("goForward")}
                              disabled={!trail.canGoForward}
                              onClick={() => trail.go("forward")}
                            />
                          </>
                        )}
                      </div>
                      <div className="workspace-titlebar-space" />
                      {extraShown && TitlebarView ? (
                        <div ref={extraSlot} className="workspace-titlebar-extra">
                          <TitlebarView />
                        </div>
                      ) : null}
                      {!trailingShown ? null : (
                        <div className="workspace-titlebar-trailing">
                          {panelOpen ? (
                            <PanelMaximize
                              maximized={panelMaximized}
                              onToggle={onTogglePanelMaximized}
                            />
                          ) : null}
                          <PanelToggle shown={panelOpen} onToggle={onTogglePanel} />
                        </div>
                      )}
                    </WorkspaceTitlebar>
                    <div
                      ref={root}
                      className="workspace"
                      data-workspace
                      data-host={hostKind}
                      data-surface={browserSurface ? "browser" : "window"}
                      data-desktop-theme={theme}
                      data-peek={(peek.shown && !peek.handedOff) || undefined}
                      data-sidebar={sidebarOpen ? "open" : "closed"}
                      data-list={
                        region.sessionList ? (listOpen ? "open" : "closed") : undefined
                      }
                      data-panes-alone={(!sidebarOpen && !listOpen) || undefined}
                      data-panel={panelOpen ? "open" : "closed"}
                      data-page={onPage || undefined}
                      style={
                        {
                          "--workspace-sidebar-width": `${sidebarWidth}px`,
                          ...(region.sessionList
                            ? { "--workspace-list-width": `${listWidth}px` }
                            : {}),
                        } as CSSProperties
                      }
                    >
                      <Covered by={covered}>
                        {sidebarOpen ? null : (
                          <EdgePeekStrip peek={peek} onDragOut={onRevealSidebar} />
                        )}
                      </Covered>
                      <ContentMark root={root} />
                      <ColumnFit
                        windowWidth={windowWidth}
                        fullWidth={fullWidth}
                        page={onPage}
                        sidebarWidth={sidebarWidth}
                        listWidth={listWidth}
                      />
                      <ListMeasureHold root={root} />
                      <FoldMark root={root} windowOpen={sidebarOpen} />
                      <Covered by={covered}>
                        <Columns
                          region={region}
                          sidebarOpen={sidebarOpen}
                          listOpen={listOpen}
                          sidebarWidth={sidebarWidth}
                          listWidth={listWidth}
                          splitPanes={splitPanes}
                          onSidebarDragStart={onSidebarDragStart}
                          onSidebarDragMove={onSidebarDragMove}
                          onListDragStart={onListDragStart}
                          onListDragMove={onListDragMove}
                        />
                      </Covered>
                      <WorkspacePanel
                        open={panelOpen}
                        maximized={panelMaximized}
                        hidden={onPage}
                        width={panelWidth}
                        onDragStart={onPanelDragStart}
                        onDragMove={onPanelDragMove}
                      />
                      <Covered by={covered}>
                        {region.showAgents ? null : <OverviewLayer root={root} />}
                        <NewChannelHost />
                        <PlaceView />
                      </Covered>
                      <ShareDialogHost />
                      <HandoverDialogHost />
                      <ShareBoxHost />
                      <ChannelSettingsHost
                        request={channelSettings}
                        onClose={onCloseChannelSettings}
                      />
                      <ChatViews />
                      <DeleteSessionHost />
                      <LinkPreviewHost landing={links} />
                      {switcher ? (
                        <SwitcherHost
                          mode={switcher}
                          onClose={onCloseSwitcher}
                          onPick={onPickSwitcher}
                        />
                      ) : null}
                    </div>
                  </div>
                </FlipScope>
              </SidebarViewProvider>
            </SidebarPeekProvider>
          </ListedChannelProvider>
        </EscapeScopesProvider>
      </WorkspaceFrameProvider>
    </OverviewQuietProvider>
  )
}

function Covered({ by, children }: { by: boolean; children: ReactNode }) {
  return (
    <div className="workspace-covered" inert={by || undefined}>
      {children}
    </div>
  )
}

const Columns = memo(function Columns({
  region,
  sidebarOpen,
  listOpen,
  sidebarWidth,
  listWidth,
  splitPanes,
  onSidebarDragStart,
  onSidebarDragMove,
  onListDragStart,
  onListDragMove,
}: {
  region: SidebarRegion
  sidebarOpen: boolean
  listOpen: boolean
  sidebarWidth: number
  listWidth: number
  splitPanes: SplitPanesSource
  onSidebarDragStart: () => void
  onSidebarDragMove: (delta: number) => void
  onListDragStart: () => void
  onListDragMove: (delta: number) => void
}) {
  const limits = region.sidebar.limits
  const Sidebar = region.sidebar.view
  return (
    <>
      {Sidebar === undefined ? (
        <SourceList variant={region.sidebar.variant} open={sidebarOpen} />
      ) : (
        <Sidebar open={sidebarOpen} />
      )}
      {sidebarOpen ? (
        <ResizeEdge
          label="Resize sidebar"
          value={{ now: sidebarWidth, min: limits.min, max: limits.max }}
          onStart={onSidebarDragStart}
          onMove={onSidebarDragMove}
        />
      ) : null}
      <div className="workspace-content">
        {region.sessionList ? <SessionList /> : null}
        {region.sessionList && (listOpen || sidebarOpen) ? (
          <ResizeEdge
            label="Resize chat list"
            className={
              listOpen
                ? "workspace-list-edge"
                : "workspace-list-edge workspace-edge-folded"
            }
            value={{
              now: listOpen ? listWidth : 0,
              min: sessionListLimits.min,
              max: sessionListLimits.max,
            }}
            onStart={onListDragStart}
            onMove={onListDragMove}
          />
        ) : null}
        {region.content ? (
          <region.content panes={<PaneGrid source={splitPanes} />} />
        ) : (
          <PaneGrid source={splitPanes} />
        )}
      </div>
    </>
  )
})
