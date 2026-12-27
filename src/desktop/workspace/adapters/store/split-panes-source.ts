import type { SplitPanesSource } from "../../../split-panes"
import type { DesktopStore } from "../../../store"
import { paneItemOf } from "../../model/pane-item"
import { contentKind } from "../../application/workspace-state"
import { commitDrop, equalizePanes, fitPanes, measureRoom, resizePanes } from "./commands"

export function workspaceSplitPanes(store: DesktopStore): SplitPanesSource {
  const workspace = () => store.getState().workspace
  return {
    layout: () => workspace().panes,
    subscribe: (onChange) => store.subscribe(onChange),
    watched: () => [workspace().content, workspace().chrome],
    holds: (key) => {
      const item = paneItemOf(key)
      return (
        item?.kind === "page" ||
        (item?.kind === "session" && Object.hasOwn(workspace().sessions, item.sessionId))
      )
    },
    targetable: () => contentKind(workspace().content) === "panes",
    measure: () => store.dispatch(measureRoom()),
    commitDrop: (drop) => store.dispatch(commitDrop(drop)),
    resize: (move) => store.dispatch(resizePanes(move)),
    equalize: () => store.dispatch(equalizePanes()),
    fit: () => store.dispatch(fitPanes()),
  }
}
