import {
  paneCount,
  panesOf,
  removePane,
  type PaneLayout,
} from "../../split-panes/model/pane-layout"
import { paneItemOf } from "../../workspace/model/pane-item"
import { leadTab, type ProjectTab } from "./project-tabs"

export interface PaneHomes {
  readonly front: string | null
  readonly panes: PaneLayout | null
  readonly layouts: Readonly<Record<string, PaneLayout | null>>
}

export type HeldPages = ReadonlyMap<string, string>

export const projectOfKey = (key: string) => key.slice(0, key.lastIndexOf("/"))
export const tabIdOf = (key: string) => key.slice(key.lastIndexOf("/") + 1)

export function pagesOf(layout: PaneLayout | null): readonly string[] {
  if (layout === null) return []
  return panesOf(layout).flatMap((pane) => {
    const item = paneItemOf(pane.item)
    return item?.kind === "page" ? [item.pageId] : []
  })
}

export function withoutPages(
  layout: PaneLayout | null,
  gone: (pageId: string) => boolean,
): PaneLayout | null {
  let kept = layout
  if (layout === null) return null
  for (const pane of panesOf(layout)) {
    const item = paneItemOf(pane.item)
    if (kept === null || item?.kind !== "page" || !gone(item.pageId)) continue
    kept = paneCount(kept) === 1 ? null : removePane(kept, pane.key)
  }
  return kept
}

export function layoutAt(homes: PaneHomes, key: string): PaneLayout | null {
  if (key === homes.front) return homes.panes
  return Object.hasOwn(homes.layouts, key) ? (homes.layouts[key] ?? null) : null
}

export function heldPages(homes: PaneHomes): HeldPages {
  const held = new Map<string, string>()
  const keys = new Set(Object.keys(homes.layouts))
  if (homes.front !== null) keys.add(homes.front)
  for (const key of keys)
    for (const page of pagesOf(layoutAt(homes, key)))
      if (page !== tabIdOf(key)) held.set(page, key)
  return held
}

export function onePlaceEach(homes: PaneHomes, open: ReadonlySet<string>): PaneHomes {
  const { front } = homes
  const stray = (page: string, key: string) => !open.has(page) && tabIdOf(key) !== page
  const panes = withoutPages(homes.panes, (page) => front === null || stray(page, front))
  const taken = new Set(pagesOf(panes))
  let layouts = homes.layouts
  const own = (key: string) => pagesOf(homes.layouts[key] ?? null).includes(tabIdOf(key))
  const saved = Object.entries(homes.layouts).sort(
    ([a], [b]) => Number(own(a)) - Number(own(b)),
  )
  for (const [key, layout] of saved) {
    const kept = withoutPages(
      layout,
      (page) => stray(page, key) || (taken.has(page) && key !== front),
    )
    if (key !== front) for (const page of pagesOf(kept)) taken.add(page)
    if (kept !== layout) layouts = { ...layouts, [key]: kept }
  }
  return panes === homes.panes && layouts === homes.layouts
    ? homes
    : { front, panes, layouts }
}

export function stripTabs(
  tabs: readonly ProjectTab[],
  held: HeldPages,
): readonly ProjectTab[] {
  return tabs.some((tab) => held.has(tab.id))
    ? tabs.filter((tab) => !held.has(tab.id))
    : tabs
}

export function stripIds(home: boolean, tabs: readonly ProjectTab[]): readonly string[] {
  if (tabs.length === 0) return []
  const ids = tabs.map((tab) => tab.id)
  return home ? [leadTab, ...ids] : ids
}

export function fullIndex(
  tabs: readonly ProjectTab[],
  held: HeldPages,
  id: string,
  index: number,
): number {
  const others = tabs.filter((tab) => tab.id !== id)
  const before = others.filter((tab) => !held.has(tab.id))[index]
  return before === undefined ? others.length : others.indexOf(before)
}
