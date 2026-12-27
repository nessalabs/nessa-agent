import { useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { useHostContext } from "../adapters/dom/host-context"
import { LazyAppView } from "../app/ui/lazy-app-view"
import { hostDraws } from "../model/host-table"
import type { WidgetRef } from "../model/widget-ref"
import type { WidgetAnswer } from "../model/widget-state"
import { readsHostSize, type WidgetHost, type WidgetPlugin } from "./plugin"
import { offeredBy, WidgetAnswerOf } from "./widget-answer"
import { WidgetLine, WidgetWaiting } from "./widget-line"
import "./widgets.css"

export function InlineWidget({
  widget,
  host,
  openElsewhere = false,
}: {
  widget: WidgetRef
  host: WidgetHost
  openElsewhere?: boolean
}) {
  return (
    <WidgetAnswerOf widget={widget}>
      {(answer, plugin) => (
        <InlineCard
          id={widget.id}
          answer={answer}
          plugin={plugin}
          host={host}
          openElsewhere={openElsewhere}
        />
      )}
    </WidgetAnswerOf>
  )
}

function InlineCard({
  id,
  answer,
  plugin,
  host,
  openElsewhere,
}: {
  id: string
  answer: WidgetAnswer
  plugin: WidgetPlugin | undefined
  host: WidgetHost
  openElsewhere: boolean
}) {
  const card = useRef<HTMLDivElement>(null)
  const draws = hostDraws(
    "inline",
    answer,
    offeredBy(plugin),
    openElsewhere && plugin?.kind === "app",
  )
  const context = useHostContext(card, draws.kind === "view" && readsHostSize(plugin))
  const View = plugin?.kind === "native" ? plugin.views.inline : undefined
  return (
    <div ref={card} className="widget-inline" data-widget-inline={draws.kind}>
      {draws.kind === "view" && plugin?.kind === "app" ? (
        <LazyAppView
          plugin={plugin}
          id={id}
          place="inline"
          host={host}
          context={context}
        />
      ) : draws.kind === "view" && View ? (
        <View id={id} place="inline" host={host} context={context} />
      ) : draws.kind === "row" ? (
        <div className="widget-inline-row">
          <span className="widget-inline-title">{draws.title}</span>
          <Button size="sm" variant="ghost" onClick={() => host.open("panel")}>
            Open
          </Button>
        </div>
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
