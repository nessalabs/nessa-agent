/**
 * The host context a view reads (`HostContext`), from the page: the theme the
 * document wears (its `dark` class, which the design system's tokens
 * follow), the browser's language, and the place's size as laid out,
 * followed as it changes. Nothing of the window's chrome lies over a place a
 * host draws in — the panel's tabs and the window's header sit above its body —
 * so its safe area is none.
 *
 * The size is nessa_ui's `useMeasuredSize` (registry item `size-observer`),
 * which owns when an element is measured again: a box resize, a content
 * change, or a web font loading — the last two being resizes WebKit does not
 * always report. Its own `size-observer.test.ts` holds that each is reported.
 * `widgets.mjs --only host-size` holds what this reports to the place's box,
 * in whole pixels, in Chromium and WebKit.
 *
 * The first read is synchronous, in a layout effect, and it lays the place
 * out. It runs only when `readsSize` is set: the ref passed otherwise is
 * empty, and the effect returns before touching layout. A view that does
 * not read `context.size` pays nothing for it.
 */
import { useMemo, useRef, useSyncExternalStore, type RefObject } from "react"
import { useMeasuredSize } from "@nessa-ui/react/lib/size-observer"
import type { HostContext } from "../../model/widget-state"

const noInsets = { top: 0, right: 0, bottom: 0, left: 0 } as const

function followTheme(listener: () => void) {
  const observer = new MutationObserver(listener)
  observer.observe(document.documentElement, { attributeFilter: ["class"] })
  return () => observer.disconnect()
}

const themeNow = () =>
  document.documentElement.classList.contains("dark") ? "dark" : "light"

export function useHostContext(
  place: RefObject<HTMLElement | null>,
  readsSize: boolean,
): HostContext {
  const unmeasured = useRef<HTMLElement | null>(null)
  const size = useMeasuredSize(readsSize ? place : unmeasured)
  const theme = useSyncExternalStore(followTheme, themeNow)
  const locale = navigator.language
  // One value while nothing in it changes, so a view memoised on it draws only for a change.
  return useMemo(
    () => ({ theme, locale, size, safeArea: noInsets }),
    [theme, locale, size],
  )
}
