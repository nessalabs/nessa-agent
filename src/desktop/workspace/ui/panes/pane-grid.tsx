import { memo, useCallback } from "react"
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
import { AppPane } from "./app-pane"
import { BrowserPane } from "./browser-pane"
import { EmptyWorkspace } from "./empty-state"
import { Pane } from "./pane"
import { TerminalPane } from "./terminal-pane"
import { WidgetWindow } from "./widget-window"
import "./panes.css"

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
      <WidgetWindow />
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
      <BrowserPane placement={placement} frame={frame} multi={multi} pageId={pageId} />
    )
  if (held?.kind === "terminal")
    return (
      <TerminalPane
        placement={placement}
        frame={frame}
        multi={multi}
        terminalId={held.terminalId}
      />
    )
  if (held?.kind === "app")
    return <AppPane placement={placement} frame={frame} multi={multi} app={held.app} />
  return (
    <Pane
      placement={placement}
      frame={frame}
      multi={multi}
      heldSession={held?.kind === "session" ? held.sessionId : undefined}
    />
  )
})
