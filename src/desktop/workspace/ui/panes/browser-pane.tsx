import { memo, useLayoutEffect, useRef } from "react"
import { PageSlot } from "../../../browser/page-slot"
import type { PaneFrame } from "../../../split-panes"
import type { PanePlacement } from "../../../split-panes/model/pane-sizing"
import { PaneFocusMark } from "./pane-focus-mark"
import { usePaneFocus } from "./use-pane-focus"

export const BrowserPane = memo(function BrowserPane({
  placement,
  frame,
  multi,
  pageId,
}: {
  placement: PanePlacement
  frame: PaneFrame
  multi: boolean
  pageId: string
}) {
  const key = placement.key
  const pane = useRef<HTMLElement>(null)
  const { onPointerDown: take } = usePaneFocus(key)
  useLayoutEffect(() => {
    const element = pane.current
    if (!element) return
    element.addEventListener("pointerdown", take, true)
    element.addEventListener("focusin", take)
    return () => {
      element.removeEventListener("pointerdown", take, true)
      element.removeEventListener("focusin", take)
    }
  }, [take])
  return (
    <article
      ref={pane}
      className="workspace-pane workspace-browser-pane"
      {...frame}
      aria-label="Browser"
      data-multi={multi || undefined}
      data-window-end={
        (placement.row === 0 && placement.column === placement.columns - 1) || undefined
      }
    >
      <PaneFocusMark paneKey={key} multi={multi} />
      <PageSlot pageId={pageId} pane={key} multi={multi} />
    </article>
  )
})
