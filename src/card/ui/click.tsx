import { Kbd } from "@nessa-ui/react/kbd"
import { MiniViewAction } from "@nessa-ui/react/mini-view"

import type { CardClick as Click } from "../application/card-page"

export function CardClick({
  face: {
    app,
    name,
    reason,
    count: { seconds, keys },
  },
  onClick,
}: {
  face: Click
  onClick: (isYes: boolean) => void
}) {
  const hint = (key: string) =>
    keys === "none" ? null : (
      <Kbd aria-hidden="true" data-soon={keys === "soon" || undefined}>
        {key}
      </Kbd>
    )
  return (
    <>
      <div role="status" className="screen-card-asks">
        <p>
          Click “{name}” in {app}?
        </p>
        <p className="screen-card-quiet nessa-text-4">{reason}</p>
      </div>
      <div className="screen-card-click">
        <MiniViewAction emphasis="quiet" onClick={() => onClick(false)}>
          Don’t{hint("esc")}
        </MiniViewAction>
        <MiniViewAction
          emphasis="main"
          disabled={keys === "soon"}
          onClick={() => onClick(true)}
        >
          {seconds === null ? "Click" : `Click in ${seconds}`}
          {hint("tab")}
        </MiniViewAction>
      </div>
    </>
  )
}
