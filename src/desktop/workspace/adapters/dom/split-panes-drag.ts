import type { SplitPanesDragOptions } from "../../../split-panes"
import { focusedPaneAttribute } from "./focus"

export const dragCardSize = { width: 280, height: 44 } as const

export function carriedName(pane: Element | null, pressed: Element): string {
  const named = (pane ?? pressed).querySelector(
    ".workspace-pane-title, .desktop-list-row-label, .browser-address-host",
  )
  return (
    named?.textContent ?? pane?.getAttribute("aria-label") ?? pressed.textContent ?? ""
  )
}

export const dragCard: SplitPanesDragOptions["copyOf"] = (
  _carried,
  { pressed, pane, picture },
) => {
  const origin = pane ?? pressed
  const card = document.createElement("div")
  card.className = "workspace-drag-card"
  const icon =
    origin.querySelector(
      ".app-face, .browser-tab-favicon, .browser-address-favicon, .project-tab-icon > *",
    ) ?? origin.querySelector(".workspace-pane-name > svg")
  if (icon) card.append(picture(icon))
  const title = document.createElement("span")
  title.className = "workspace-drag-title"
  title.dir = "auto"
  title.textContent = carriedName(pane, pressed)
  card.append(title)
  return card
}

export function coveringPanes(root: HTMLElement): readonly Element[] {
  const { sidebar, list } = root.dataset
  return [
    sidebar === "open" || "peek" in root.dataset
      ? root.querySelector(".workspace-sidebar")
      : null,
    list === "open" ? root.querySelector(".workspace-list") : null,
    root.querySelector("body.may-park [data-park-spot]"),
  ].flatMap((column) => (column ? [column] : []))
}

const titlebarOf = (root: HTMLElement) =>
  root.parentElement?.querySelector<HTMLElement>(".workspace-titlebar") ?? null

export function workspaceDragOptions(): SplitPanesDragOptions {
  return {
    copyOf: dragCard,
    copySize: dragCardSize,
    previewPanes: false,
    covered: coveringPanes,
    stripped: [focusedPaneAttribute],
    clearOf: titlebarOf,
  }
}
