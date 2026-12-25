import type { PaneKey } from "../../../split-panes/model/pane-layout"

export function headerBar({
  pane,
  multi,
}: {
  /** The pane the bar heads; none for the window. */
  pane: PaneKey | null
  multi: boolean
}) {
  const movesWindow = !multi || pane === null
  return {
    bar: {
      "data-split-keeps": pane === null ? undefined : "top-left",
      "data-drag-pane": movesWindow || pane === null ? undefined : pane,
    },
  } as const
}
