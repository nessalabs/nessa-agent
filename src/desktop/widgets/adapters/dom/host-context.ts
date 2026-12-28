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
  return useMemo(
    () => ({ theme, locale, size, safeArea: noInsets }),
    [theme, locale, size],
  )
}
