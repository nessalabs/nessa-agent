import { useRef } from "react"
import { useHostContext } from "../adapters/dom/host-context"
import { LazyAppView } from "../app/ui/lazy-app-view"
import { hostDraws } from "../model/host-table"
import type { OpenPlace, WidgetAnswer } from "../model/widget-state"
import { readsHostSize, type WidgetHost, type WidgetPlugin } from "./plugin"
import { offeredBy } from "./widget-answer"
import { WidgetLine, WidgetWaiting } from "./widget-line"
import "./widgets.css"

export const widgetBodyAttribute = "data-widget-body"

export function WidgetBody({
  id,
  place,
  answer,
  plugin,
  host,
}: {
  id: string
  place: OpenPlace
  answer: WidgetAnswer
  plugin: WidgetPlugin | undefined
  host: WidgetHost
}) {
  const body = useRef<HTMLDivElement>(null)
  const draws = hostDraws(place, answer, offeredBy(plugin))
  const context = useHostContext(body, draws.kind === "view" && readsHostSize(plugin))
  const View = plugin?.kind === "native" ? plugin.views[place] : undefined
  return (
    <div
      ref={body}
      className="widget-body"
      data-place={place}
      {...{ [widgetBodyAttribute]: "" }}
      tabIndex={-1}
    >
      {draws.kind === "view" && plugin?.kind === "app" ? (
        <LazyAppView
          plugin={plugin}
          id={id}
          place={place}
          host={host}
          context={context}
        />
      ) : draws.kind === "view" && View ? (
        <View id={id} place={place} host={host} context={context} />
      ) : draws.kind === "waiting" ? (
        <WidgetWaiting name={draws.name} />
      ) : draws.kind === "line" ? (
        <WidgetLine
          text={draws.text}
          closes={draws.closes}
          onClose={() => host.close()}
        />
      ) : null}
    </div>
  )
}
