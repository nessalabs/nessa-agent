import { memo, Suspense, useCallback, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { SplitPanes, type ShownPane, type SplitPanesSource } from "../../../split-panes"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectFailure,
  selectFailureStages,
  selectPanePage,
  selectPaneSession,
  selectWindowWidget,
} from "../../adapters/store/selectors"
import { paneItemOf } from "../../model/pane-item"
import type { AppPane } from "./app-pane"
import type { BrowserPane } from "./browser-pane"
import { EmptyWorkspace } from "./empty-state"
import { Pane } from "./pane"
import type { TerminalPane } from "./terminal-pane"
import type { WidgetWindow } from "./widget-window"
import "./panes.css"

const terminalPaneSurface = lazySurface<ComponentProps<typeof TerminalPane>>(
  "Terminal",
  () => import("./terminal-pane").then((module) => ({ default: module.TerminalPane })),
)
const appPaneSurface = lazySurface<ComponentProps<typeof AppPane>>("App pane", () =>
  import("./app-pane").then((module) => ({ default: module.AppPane })),
)
const browserPaneSurface = lazySurface<ComponentProps<typeof BrowserPane>>(
  "Browser pane",
  () => import("./browser-pane").then((module) => ({ default: module.BrowserPane })),
)
const widgetWindowSurface = lazySurface<ComponentProps<typeof WidgetWindow>>(
  "Widget window",
  () => import("./widget-window").then((module) => ({ default: module.WidgetWindow })),
)

export const PaneGrid = memo(function PaneGrid({ source }: { source: SplitPanesSource }) {
  const failure = useWorkspaceSelector(selectFailure)
  const stages = useWorkspaceSelector(selectFailureStages)
  const windowWidget = useWorkspaceSelector(selectWindowWidget)
  const renderPane = useCallback((shown: ShownPane) => <ShownPaneOf {...shown} />, [])
  return (
    <main
      className="workspace-chat"
      data-flip="region"
      data-flip-id="chat"
      aria-label="Conversations"
      data-window-widget={windowWidget ? "" : undefined}
    >
      <SplitPanes
        source={source}
        renderPane={renderPane}
        empty={<EmptyWorkspace failure={failure} stages={stages} />}
      />
      {windowWidget ? (
        <SurfaceBoundary place="inline">
          <Suspense fallback={null}>
            <widgetWindowSurface.Surface />
          </Suspense>
        </SurfaceBoundary>
      ) : null}
    </main>
  )
})

const ShownPaneOf = memo(function ShownPaneOf({ placement, frame, multi }: ShownPane) {
  const sessionId = useWorkspaceSelector((state) =>
    selectPaneSession(state, placement.key),
  )
  const page = useWorkspaceSelector((state) => selectPanePage(state, placement.key))
  const held = sessionId === null ? paneItemOf(placement.item) : null
  const pageId = page ?? (held?.kind === "page" ? held.pageId : null)
  if (pageId !== null)
    return (
      <SurfaceBoundary place="inline">
        <Suspense fallback={null}>
          <browserPaneSurface.Surface
            placement={placement}
            frame={frame}
            multi={multi}
            pageId={pageId}
          />
        </Suspense>
      </SurfaceBoundary>
    )
  if (held?.kind === "terminal")
    return (
      <SurfaceBoundary place="inline">
        <Suspense fallback={null}>
          <terminalPaneSurface.Surface
            placement={placement}
            frame={frame}
            multi={multi}
            terminalId={held.terminalId}
          />
        </Suspense>
      </SurfaceBoundary>
    )
  if (held?.kind === "app")
    return (
      <SurfaceBoundary place="inline">
        <Suspense fallback={null}>
          <appPaneSurface.Surface
            placement={placement}
            frame={frame}
            multi={multi}
            app={held.app}
          />
        </Suspense>
      </SurfaceBoundary>
    )
  return (
    <Pane
      placement={placement}
      frame={frame}
      multi={multi}
      heldSession={held?.kind === "session" ? held.sessionId : undefined}
    />
  )
})
