import { useLayoutEffect, useState } from "react"
import type { PaneKey } from "../../../split-panes/model/pane-layout"
import { HeaderSliver } from "../../../ui/header-art"
import { focusedPaneAttribute } from "../../adapters/dom/focus"
import { useWorkspaceStore } from "../../adapters/store/hooks"
import { selectFocusedPaneKey } from "../../adapters/store/selectors"

function markPane(paneKey: PaneKey, multi: boolean, focused: boolean) {
  const article = document.querySelector<HTMLElement>(`[data-pane-key="${paneKey}"]`)
  if (!article) return
  if (focused && multi) article.setAttribute("data-focused", "")
  else article.removeAttribute("data-focused")
  if (focused) article.setAttribute(focusedPaneAttribute, "")
  else article.removeAttribute(focusedPaneAttribute)
}

export function PaneFocusMark({ paneKey, multi }: { paneKey: PaneKey; multi: boolean }) {
  const store = useWorkspaceStore()
  useLayoutEffect(() => {
    let active = true
    let frame = 0
    let focused = selectFocusedPaneKey(store.getState()) === paneKey
    markPane(paneKey, multi, focused)
    const unsubscribe = store.subscribe(() => {
      const next = selectFocusedPaneKey(store.getState()) === paneKey
      if (next === focused) return
      focused = next
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => {
        if (active) markPane(paneKey, multi, next)
      })
    })
    return () => {
      active = false
      cancelAnimationFrame(frame)
      unsubscribe()
    }
  }, [store, paneKey, multi])
  return null
}

export function FocusedSliver({ paneKey }: { paneKey: PaneKey }) {
  const store = useWorkspaceStore()
  const [moving, setMoving] = useState(
    () => selectFocusedPaneKey(store.getState()) === paneKey,
  )
  useLayoutEffect(() => {
    let active = true
    let frame = 0
    let movingNow = selectFocusedPaneKey(store.getState()) === paneKey
    setMoving(movingNow)
    const unsubscribe = store.subscribe(() => {
      const next = selectFocusedPaneKey(store.getState()) === paneKey
      if (next === movingNow) return
      movingNow = next
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => {
        if (active) setMoving(next)
      })
    })
    return () => {
      active = false
      cancelAnimationFrame(frame)
      unsubscribe()
    }
  }, [store, paneKey])
  return <HeaderSliver moving={moving} />
}
