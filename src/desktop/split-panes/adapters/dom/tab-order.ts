import type { KeyboardEvent as ReactKeyboardEvent } from "react"
import { panesOf, type PaneLayout } from "../../model/pane-layout"

const tabbable =
  'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])'

function stops(scope: ParentNode): HTMLElement[] {
  return [...scope.querySelectorAll<HTMLElement>(tabbable)].filter(
    (element) =>
      element.tabIndex >= 0 &&
      !element.closest('[inert], [aria-hidden="true"]') &&
      element.getClientRects().length > 0,
  )
}

export function paneTabOrder(layout: () => PaneLayout | null) {
  return (event: ReactKeyboardEvent<HTMLElement>) => {
    if (event.key !== "Tab" || event.altKey || event.metaKey || event.ctrlKey) return
    const grid = event.currentTarget
    const from = (event.target as Element).closest<HTMLElement>("[data-pane-key]")
    const panes = layout()
    if (!from || !panes) return
    const here = stops(from)
    const at = here.indexOf(event.target as HTMLElement)
    const back = event.shiftKey
    if (at < 0 || (back ? at > 0 : at < here.length - 1)) return
    const order = panesOf(panes).map((pane) => pane.key)
    const index = order.indexOf(Number(from.dataset.paneKey))
    const neighbour = order[index + (back ? -1 : 1)]
    const next =
      neighbour === undefined
        ? outside(grid, back)
        : (() => {
            const pane = grid.querySelector(`[data-pane-key="${neighbour}"]`)
            const there = pane ? stops(pane) : []
            return back ? there.at(-1) : there[0]
          })()
    if (!next) return
    event.preventDefault()
    next.focus()
  }
}

function outside(grid: HTMLElement, back: boolean): HTMLElement | undefined {
  const all = stops(document)
  const outsideGrid = all.filter((element) => !grid.contains(element))
  const after = outsideGrid.filter(
    (element) =>
      grid.compareDocumentPosition(element) &
      (back ? Node.DOCUMENT_POSITION_PRECEDING : Node.DOCUMENT_POSITION_FOLLOWING),
  )
  return back ? after.at(-1) : after[0]
}
