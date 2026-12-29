import { useEffect, type RefObject } from "react"
import { gridOf, marks } from "../../../split-panes"
import { focusedPane } from "../../../split-panes/model/pane-layout"
import { inModal } from "../../../adapters/modal"
import { composerFieldSelector } from "../../../model/composer-field"
import type { DesktopStore } from "../../../store"
import { widgetBodyAttribute } from "../../../widgets"
import { paneItemKey, widgetItem } from "../../model/pane-item"
import {
  selectContentKind,
  selectFocusedPaneKey,
  selectWindowWidget,
} from "../store/selectors"
import { arrivalWaitingAttribute } from "./arrival"

export const focusedPaneAttribute = "data-pane-focused"

export const widgetWindowAttribute = "data-widget-window"

export const panelWidgetAttribute = "data-panel-widget"

export const chatPanelAttribute = "data-chat-panel"

export function retireHomeFocus(
  home: HTMLElement | null,
  current: () => boolean,
): () => void {
  const held = document.activeElement
  if (
    !home?.isConnected ||
    !current() ||
    !(held instanceof HTMLElement) ||
    !home.contains(held) ||
    inModal(held)
  )
    return () => {}
  held.blur()
  return () => {
    if (
      current() &&
      home.isConnected &&
      held.isConnected &&
      home.contains(held) &&
      !inModal(held) &&
      held.closest('[inert], [aria-hidden="true"]') === null &&
      document.activeElement === document.body
    )
      held.focus({ preventScroll: true })
  }
}

function caretTarget(scope: ParentNode): HTMLElement | null {
  const windowWidget = scope.querySelector<HTMLElement>(`[${widgetWindowAttribute}]`)
  const region = windowWidget ?? scope
  const selector = windowWidget
    ? `[${widgetBodyAttribute}]`
    : `[${focusedPaneAttribute}] .desktop-composer ${composerFieldSelector}, [${focusedPaneAttribute}] [${widgetBodyAttribute}]`
  const candidates = [...region.querySelectorAll<HTMLElement>(selector)]
  return (
    candidates.find(
      (element) =>
        element.closest(
          `[inert], [${marks.reflow}], [${marks.flying}], [${marks.measuring}], [${arrivalWaitingAttribute}]`,
        ) === null,
    ) ?? null
  )
}

function panelTarget(scope: ParentNode): HTMLElement | null {
  const body = scope.querySelector<HTMLElement>(
    `[${panelWidgetAttribute}] [${widgetBodyAttribute}]`,
  )
  return body && body.closest("[inert]") === null ? body : null
}

export const focusBudgetMs = 1000

export interface FocusClock {
  now(): number
}

export const performanceFocusClock: FocusClock = {
  now: () => performance.now(),
}

export function focusInFront(
  scope: ParentNode = document,
  clock: FocusClock = performanceFocusClock,
  done: () => void = () => {},
): () => void {
  return focusAfterPaint(() => caretTarget(scope), clock, done)
}

export function focusAfterPaint(
  target: () => HTMLElement | null,
  clock: FocusClock = performanceFocusClock,
  done: () => void = () => {},
): () => void {
  let frame = 0
  let active = true
  const held = document.activeElement
  let started: number | undefined
  const attempt = () => {
    if (!active) return
    const now = clock.now()
    const begun = (started ??= now)
    const field = target()
    if (!field) {
      if (now - begun >= focusBudgetMs) return done()
      frame = requestAnimationFrame(attempt)
      return
    }
    frame = requestAnimationFrame(() => {
      if (!active) return
      const focus = document.activeElement
      if (inModal(focus) || field.closest("[inert]") || field.contains(focus))
        return done()
      if (focus !== held && focus !== document.body && focus !== field) return done()
      if (target() !== field) {
        if (clock.now() - begun >= focusBudgetMs) return done()
        return attempt()
      }
      field.focus({ preventScroll: true })
      done()
    })
  }
  frame = requestAnimationFrame(attempt)
  return () => {
    active = false
    cancelAnimationFrame(frame)
  }
}

function signature(store: DesktopStore): {
  pane: string
  rest: string
  shown: string
  panel: number
} {
  const state = store.getState()
  const { panes, panelAsked: panel } = state.workspace
  const widget = selectWindowWidget(state)
  const shown = widget ? paneItemKey(widgetItem(widget)) : selectContentKind(state)
  if (!panes) return { pane: "", rest: "", shown, panel }
  const pane = focusedPane(panes)
  return {
    pane: String(pane.key),
    rest: `${pane.item}:${panes.columns.map((column) => column.panes.length).join(",")}`,
    shown,
    panel,
  }
}

export function useFocusFollowsPane(
  store: DesktopStore,
  root: RefObject<HTMLElement | null>,
  clock: FocusClock = performanceFocusClock,
): void {
  useEffect(() => {
    const scope = root.current
    if (!scope) return
    let stop = () => {}
    let active = true
    const frames = new Set<number>()
    const afterPaint = (action: () => void) => {
      const frame = requestAnimationFrame(() => {
        frames.delete(frame)
        if (active) action()
      })
      frames.add(frame)
    }
    let last: Element | null = null
    let lastInPanel = false

    const follow = () => {
      stop()
      stop = focusAfterPaint(() => {
        const key = selectFocusedPaneKey(store.getState())
        const marked = scope.querySelector<HTMLElement>(`[${focusedPaneAttribute}]`)
        if (key !== null && marked?.getAttribute("data-pane-key") !== String(key))
          return null
        return caretTarget(scope)
      }, clock)
    }
    const settle = (moved: boolean) => {
      const active = document.activeElement
      const lost = !active || active === document.body
      if (inModal(active)) return
      const key = selectFocusedPaneKey(store.getState())
      const marked = scope.querySelector<HTMLElement>(`[${focusedPaneAttribute}]`)
      const markAgrees =
        key === null || marked?.getAttribute("data-pane-key") === String(key)
      const inFocused =
        markAgrees && !lost && active.closest(`[${focusedPaneAttribute}]`) !== null
      const grid = gridOf(scope)
      const inOtherPane = !lost && !inFocused && grid?.contains(active) === true
      if (lost || inOtherPane || (moved && !inFocused)) follow()
    }
    const windowDrawn = () => scope.querySelector(`[${widgetWindowAttribute}]`) !== null
    let awaited: { readonly held: Element | null } | null = null
    const intoWindow = () => {
      const active = document.activeElement
      if (inModal(active)) return
      if (selectWindowWidget(store.getState()) === null || windowDrawn()) return follow()
      stop()
      awaited = { held: active }
    }
    const windowArrives = () => {
      const active = document.activeElement
      if (!awaited || !windowDrawn() || inModal(active)) return
      const { held } = awaited
      awaited = null
      if (active === held || active === document.body) follow()
    }

    const intoPanel = () => {
      if (inModal(document.activeElement)) return
      stop()
      stop = focusAfterPaint(() => panelTarget(scope), clock)
    }

    let seen = signature(store)
    const unsubscribe = store.subscribe(() => {
      const next = signature(store)
      const was = seen
      seen = next
      if (next.shown !== was.shown || next.panel !== was.panel) awaited = null
      if (next.panel !== was.panel) {
        afterPaint(intoPanel)
        return
      }
      if (next.shown === "agents") return
      if (next.shown !== "panes") {
        if (next.shown !== was.shown) afterPaint(intoWindow)
        return
      }
      const back = was.shown !== "panes"
      if (!back && next.pane === was.pane && next.rest === was.rest) return
      const moved = back || next.pane !== was.pane
      if (back) afterPaint(() => afterPaint(() => settle(moved)))
      else afterPaint(() => settle(moved))
    })

    const fellAway = (away: (held: Element) => boolean) => () => {
      if (!last || !away(last)) return
      const active = document.activeElement
      if (active !== document.body && active !== last) return
      const inPanel = lastInPanel
      last = null
      if (!inPanel) return follow()
      stop()
      stop = focusAfterPaint(() => panelTarget(scope) ?? caretTarget(scope), clock)
    }
    const leftThePage = fellAway((held) => !held.isConnected)
    const watcher = new MutationObserver(() => {
      leftThePage()
      windowArrives()
    })
    watcher.observe(scope, { childList: true, subtree: true })
    const hiding =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(fellAway((held) => held.getClientRects().length === 0))
    const watched = (target: Element) =>
      gridOf(scope)?.contains(target) === true ||
      scope.querySelector(`[${widgetWindowAttribute}]`)?.contains(target) === true ||
      target.closest(`[${chatPanelAttribute}]`) !== null
    const onFocusIn = (event: FocusEvent) => {
      const target = event.target as Element | null
      last = target && watched(target) ? target : null
      lastInPanel = last?.closest(`[${chatPanelAttribute}]`) != null
      hiding?.disconnect()
      if (last) hiding?.observe(last)
      windowArrives()
    }
    scope.addEventListener("focusin", onFocusIn)
    return () => {
      active = false
      for (const frame of frames) cancelAnimationFrame(frame)
      frames.clear()
      stop()
      unsubscribe()
      watcher.disconnect()
      hiding?.disconnect()
      scope.removeEventListener("focusin", onFocusIn)
    }
  }, [store, root, clock])
}
