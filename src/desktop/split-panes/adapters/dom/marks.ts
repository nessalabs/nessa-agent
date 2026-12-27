export const marks = {
  dragPane: "data-drag-pane",
  dragItem: "data-drag-item",
  keeps: "data-split-keeps",
  through: "data-split-through",
  scroll: "data-split-scroll",

  grid: "data-split-grid",
  multi: "data-split-multi",
  corner: "data-split-corner",
  dragCorner: "data-drag-corner",
  flipping: "data-split-flipping",
  measuring: "data-split-measuring",
  flying: "data-split-flying",
  reflow: "data-drag-reflow",
  pressing: "data-drag-pressing",
  blur: "data-drag-blur",
  carrying: "data-drag-carrying",
  card: "data-drag-card",
  lifted: "data-drag-lifted",
  waiting: "data-drag-waiting",
  takesSpare: "data-drag-takes-spare",
} as const

export const classes = {
  grid: "split-panes-grid",
  paneEdge: "split-panes-pane-edge",
  ghost: "split-panes-ghost",
  layer: "split-panes-layer",
  carrier: "split-panes-carrier",
  placeholder: "split-panes-placeholder",
  shield: "split-panes-shield",
  announcer: "split-panes-announcer",
} as const

export function reflectMark(root: HTMLElement, name: string, on: boolean): void {
  root.toggleAttribute(name, on)
  const documentElement = root.ownerDocument.documentElement
  if (documentElement !== root) documentElement.toggleAttribute(name, on)
}

export function gridOf(root: ParentNode): HTMLElement | null {
  return root.querySelector<HTMLElement>(`[${marks.grid}]`)
}
