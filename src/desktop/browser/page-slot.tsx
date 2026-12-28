import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"
import type { PaneKey } from "../split-panes/model/pane-layout"
import { useBrowserRuntime, type PageSlotAt } from "./browser-runtime"

export type { PageSlotAt }

export function PageSlot({
  pageId,
  pane,
  multi,
}: {
  pageId: string
  pane: PaneKey
  multi: boolean
}) {
  const { slots } = useBrowserRuntime()
  const slot = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const element = slot.current
    if (!element) return
    const at: PageSlotAt = { element, pane, multi }
    slots.set(pageId, at)
    return () => {
      slots.remove(pageId, at)
    }
  }, [slots, pageId, pane, multi])
  return <div ref={slot} className="browser-page-slot" />
}

export function SlottedPage({
  pageId,
  children,
}: {
  pageId: string
  children: (at: PageSlotAt | null) => ReactNode
}) {
  const { slots } = useBrowserRuntime()
  const read = useCallback(() => slots.get(pageId), [slots, pageId])
  const at = useSyncExternalStore(slots.subscribe, read)
  const [host] = useState(() => {
    const element = document.createElement("div")
    element.className = "browser-page-host"
    return element
  })
  const element = at?.element ?? null
  return (
    <>
      <HostPlace host={host} slot={element} />
      {createPortal(children(at), host)}
    </>
  )
}

function HostPlace({ host, slot }: { host: HTMLElement; slot: HTMLElement | null }) {
  useLayoutEffect(() => {
    if (!slot) return
    if (host.parentElement !== slot) slot.append(host)
    return () => {
      if (host.parentElement === slot) host.remove()
    }
  }, [host, slot])
  return null
}
