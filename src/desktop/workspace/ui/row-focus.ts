import { useEffect, type RefObject } from "react"

export interface RowPlace {
  readonly list: HTMLElement
  readonly id: string | null
  readonly node: HTMLElement
  readonly at: number
}

const LIST = "data-row-list"

function rowsOf(list: HTMLElement): HTMLElement[] {
  return [...list.querySelectorAll<HTMLElement>(list.getAttribute(LIST) ?? "")]
}

export function rowPlace(node: Element | null): RowPlace | null {
  const list = node?.closest<HTMLElement>(`[${LIST}]`)
  if (!list || !node) return null
  const row =
    node.closest<HTMLElement>(list.getAttribute(LIST) ?? "") ?? beside(node, list)
  if (!row || !list.contains(row)) return null
  return {
    list,
    id: row.getAttribute("data-session-row"),
    node: row,
    at: rowsOf(list).indexOf(row),
  }
}

function beside(node: Element, list: HTMLElement): HTMLElement | null {
  for (let at = node.parentElement; at && at !== list; at = at.parentElement) {
    const found = at.querySelectorAll<HTMLElement>(list.getAttribute(LIST) ?? "")
    if (found.length) return found.length === 1 ? found[0] : null
  }
  return null
}

function canTakeFocus(row: HTMLElement): boolean {
  return row.isConnected && row.closest('[inert], [aria-hidden="true"]') === null
}

export function focusSessionRow(id: string, root: ParentNode = document): boolean {
  const selector = `[data-session-row="${CSS.escape(id)}"]`
  const row = [...root.querySelectorAll<HTMLElement>(selector)].find(canTakeFocus)
  if (!row) return false
  const place = rowPlace(row)
  if (place) return focusRowPlace(place)
  row.focus({ preventScroll: true })
  return row.ownerDocument.activeElement === row
}

export function focusRowPlace(place: RowPlace | null): boolean {
  if (!place?.list.isConnected) return false
  const rows = rowsOf(place.list)
  const same = place.node.isConnected
    ? place.node
    : rows.find(
        (row) => place.id !== null && row.getAttribute("data-session-row") === place.id,
      )
  const next = same ?? rows[Math.min(place.at, rows.length - 1)]
  if (!next) return false
  next.focus({ preventScroll: true })
  return true
}

export function useRowFocusKept(list: RefObject<HTMLElement | null>, rows: string): void {
  useEffect(() => {
    const element = list.current
    if (!element) return
    const ownerDocument = element.ownerDocument
    element.setAttribute(LIST, rows)
    let held: RowPlace | null = null
    const onFocusIn = (event: FocusEvent) => {
      held = rowPlace(event.target as Element | null) ?? held
    }
    const onFocusOut = (event: FocusEvent) => {
      const to = event.relatedTarget as Node | null
      if (to !== null && !element.contains(to)) held = null
    }
    const onPointerDown = (event: PointerEvent) => {
      if (!element.contains(event.target as Node)) held = null
    }
    const observer = new MutationObserver(() => {
      if (!held) return
      if (held.node.isConnected) {
        held = rowPlace(held.node)
        return
      }
      const place = held
      held = null
      const active = ownerDocument.activeElement
      if (active && active !== ownerDocument.body && active.isConnected) return
      focusRowPlace(place)
    })
    element.addEventListener("focusin", onFocusIn)
    element.addEventListener("focusout", onFocusOut)
    ownerDocument.addEventListener("pointerdown", onPointerDown, true)
    observer.observe(element, { childList: true, subtree: true })
    return () => {
      element.removeAttribute(LIST)
      element.removeEventListener("focusin", onFocusIn)
      element.removeEventListener("focusout", onFocusOut)
      ownerDocument.removeEventListener("pointerdown", onPointerDown, true)
      observer.disconnect()
    }
  }, [list, rows])
}
