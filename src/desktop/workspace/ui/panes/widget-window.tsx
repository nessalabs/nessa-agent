import { memo, useCallback, useRef, useState } from "react"
import {
  WidgetAnswerOf,
  WidgetBody,
  widgetOrigin,
  widgetTitle,
  type EscapeStack,
  type WidgetAnswer,
  type WidgetPlugin,
  type WidgetCrumb,
  type WidgetRef,
} from "../../../widgets"
import { widgetWindowAttribute } from "../../adapters/dom/focus"
import { useEscapeScope, windowScope } from "../../adapters/dom/widget-escape"
import { openSession } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectWindowWidget } from "../../adapters/store/selectors"
import { useWindowWidgetHost } from "../../adapters/store/widget-hosts"
import { paneItemKey, widgetItem } from "../../model/pane-item"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceFrame } from "../workspace-frame"
import { PaneHeaderFrame } from "./pane-header-frame"
import { WidgetTrail } from "./widget-trail"

export const WidgetWindow = memo(function WidgetWindow() {
  const widget = useWorkspaceSelector(selectWindowWidget)
  if (!widget) return null
  return <WindowWidget key={paneItemKey(widgetItem(widget))} widget={widget} />
})

function WindowWidget({ widget }: { widget: WidgetRef }) {
  const root = useRef<HTMLElement>(null)
  const steps = useEscapeScope(windowScope, root)
  return (
    <WidgetAnswerOf widget={widget}>
      {(answer, plugin) => (
        <section
          ref={root}
          className="workspace-widget-window"
          {...{ [widgetWindowAttribute]: "" }}
          aria-label={widgetTitle(answer)}
        >
          <WindowParts steps={steps} widget={widget} answer={answer} plugin={plugin} />
        </section>
      )}
    </WidgetAnswerOf>
  )
}

function WindowParts({
  steps,
  widget,
  answer,
  plugin,
}: {
  steps: EscapeStack
  widget: WidgetRef
  answer: WidgetAnswer
  plugin: WidgetPlugin | undefined
}) {
  const dispatch = useWorkspaceDispatch()
  const shortcuts = useWorkspaceFrame()
  const origin = widgetOrigin(answer)
  const [crumb, setCrumb] = useState<WidgetCrumb | null>(null)
  const host = useWindowWidgetHost(widget, origin, steps, setCrumb)
  const toOrigin = useCallback(
    (sessionId: string) => dispatch(openSession({ sessionId })),
    [dispatch],
  )
  return (
    <>
      <PaneHeaderFrame
        pane={null}
        multi={false}
        name={
          <WidgetTrail
            origin={origin}
            title={widgetTitle(answer)}
            onOrigin={toOrigin}
            inner={crumb}
          />
        }
        actions={
          <>
            <IconButton
              icon="restore"
              label="Back to Panel"
              onClick={() => host.open("panel")}
            />
            <IconButton
              icon="close"
              label="Close"
              shortcut={shortcuts.shortcut("closePane")}
              onClick={host.close}
            />
          </>
        }
      />
      <div className="workspace-pane-body">
        <WidgetBody
          id={widget.id}
          place="window"
          answer={answer}
          plugin={plugin}
          host={host}
        />
      </div>
    </>
  )
}
