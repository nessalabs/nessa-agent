import { MiniView } from "@nessa-ui/react/mini-view"
import { Stat } from "@nessa-ui/react/stat"
import type { ComponentProps, ReactNode } from "react"
import type { FigureFacts } from "../model/agent-view"
import "./agent-view.css"
import "./number-card.css"

const LONG_VALUE = 14

export function NumberCard({
  viewId,
  figure,
  action,
  arrives = false,
  children,
  ...props
}: Omit<ComponentProps<typeof MiniView>, "label" | "className"> & {
  viewId: string
  figure: FigureFacts
  action?: ReactNode
  arrives?: boolean
}) {
  const from = [figure.period, figure.source].filter((each) => each !== undefined)
  return (
    <MiniView
      {...props}
      label={figure.label}
      data-view={viewId}
      data-arrives={arrives || undefined}
      data-long={figure.value.length > LONG_VALUE || undefined}
      className="agent-view-card agent-view number-card"
    >
      <div className="number-card-head">
        <Stat value={figure.value} caption={figure.label} className="number-card-stat" />
        {action}
      </div>
      {from.length ? <p className="number-card-from">{from.join(" · ")}</p> : null}
      {children}
    </MiniView>
  )
}
