import { memo } from "react"
import { appName } from "../../../installed-apps/model/app-name"
import { viewTitle } from "../../../installed-apps/model/app-views"
import type { PaneFrame } from "../../../split-panes"
import type { PanePlacement } from "../../../split-panes/model/pane-sizing"
import { AppFace } from "../../../ui/app-face/app-face"
import { tooltip } from "../../../ui/tooltip"
import { widgetBodyAttribute } from "../../../widgets/ui/widget-body"
import type { AppViewRef } from "../../model/pane-item"
import { useAppContent, usePaneViews } from "../app-content"
import { PaneFocusMark } from "./pane-focus-mark"
import { ClosePaneButton, PaneHeaderFrame } from "./pane-header-frame"
import { usePaneFocus } from "./use-pane-focus"
import "./app-pane.css"

export const AppPane = memo(function AppPane({
  placement,
  frame,
  multi,
  app,
}: {
  placement: PanePlacement
  frame: PaneFrame
  multi: boolean
  app: AppViewRef
}) {
  const key = placement.key
  const focusHandlers = usePaneFocus(key)
  const content = useAppContent()
  const name = appName(app.appId)
  const title = viewTitle(usePaneViews(), app)
  return (
    <article
      className="workspace-pane workspace-app-pane"
      {...frame}
      aria-label={title}
      data-app-pane={app.appId}
      data-app-view={app.view}
      data-multi={multi || undefined}
      {...focusHandlers}
    >
      <PaneFocusMark paneKey={key} multi={multi} />
      <PaneHeaderFrame
        pane={key}
        multi={multi}
        name={
          <>
            <AppFace face={{ kind: "app", appId: app.appId, name }} size={13} />
            <span className="workspace-pane-title workspace-truncate" {...tooltip(title)}>
              {title}
            </span>
            {title === name ? null : (
              <span className="workspace-app-pane-owner workspace-truncate">{name}</span>
            )}
          </>
        }
        actions={<ClosePaneButton pane={key} />}
      />
      <div
        className="workspace-pane-body workspace-app-pane-body"
        tabIndex={-1}
        data-split-through
        {...{ [widgetBodyAttribute]: "" }}
      >
        {content?.({ ...app, place: "pane", onPressed: focusHandlers.onPointerDown })}
      </div>
    </article>
  )
})
