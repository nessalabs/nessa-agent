/**
 * The workspace window's markup. It takes what `useWorkspaceWindow` decided
 * and does not read the store or dispatch. A view that shows one fact —
 * the content mark, the switcher — keeps that subscription itself.
 */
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

/**
 * How a layout composes the window's sidebar region: the sidebar's variant —
 * channels to choose from, or channels that disclose their sessions — its
 * width until the person drags it and the limits it is held to, and whether
 * a session list stands beside it.
 */
export interface SidebarRegion extends RegionCommands {
  readonly sidebar: {
    readonly variant: "channels" | "tree"
    readonly defaultWidth: number
    readonly limits: ColumnLimits
    readonly view?: ComponentType<{ open: boolean }>
  }
  readonly sessionList: boolean
  /** Which layout this is, as the window tells the person's agents. */
  readonly arrangement: WindowArrangement
  /**
   * What fills the content region instead of the panes alone: a layout's own
   * view, handed the panes to show when it shows a chat (the Issues layout).
   */
  readonly content?: ComponentType<{ panes: ReactNode }>
  readonly rightPanel?: boolean
  readonly showAgents?: () => UnknownAction
  readonly titlebarNewSession?: boolean
  readonly titlebarExtra?: ComponentType
  readonly activeChannel?: (state: unknown) => string | undefined
  readonly links?: LinkLanding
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
  // Places (or Shared with you) is a screen of its own: the sidebar and the
  // page beside it. The right panel and the session list are not on it, nor
  // their buttons; a maximized panel waits under it, still maximized.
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
                        {/* The expanded panel has no columns beside it to show or hide. */}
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
                        {/* The cluster's fourth control: the session list's toggle
                            where there is a list — whose head holds New Session —
                            else New Session itself. The expanded panel stands for
                            its chat: no column to show, no new chat under it. */}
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
                            label="New Chat"
                            shortcut={frame.shortcut("newSession")}
                            onClick={onNewSession}
                          />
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
                      <FoldMark root={root} />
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

/**
 * What the maximized right panel covers: inert while it does, and laid out
 * as if the wrapper were not there (`display: contents`), so the columns and
 * their selectors are untouched. Each region keeps its own `inert` besides.
 */
function Covered({ by, children }: { by: boolean; children: ReactNode }) {
  return (
    <div className="workspace-covered" inert={by || undefined}>
      {children}
    </div>
  )
}

/**
 * The sidebar region as the layout composes it, its edges, and the chat
 * area. It renders again only when a column opens or closes; each part reads
 * what it shows for itself.
 */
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
  /** The panes' source, which the chat area's grid and the window's drag share. */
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
          label="Resize Sidebar"
          value={{ now: sidebarWidth, min: limits.min, max: limits.max }}
          onStart={onSidebarDragStart}
          onMove={onSidebarDragMove}
        />
      ) : null}
      {/* What the Agents overview covers, and makes inert (`overview-layer.tsx`). */}
      <div className="workspace-content">
        {region.sessionList ? <SessionList /> : null}
        {region.sessionList && (listOpen || sidebarOpen) ? (
          <ResizeEdge
            label="Resize Chat List"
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
