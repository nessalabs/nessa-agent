import { Suspense, useCallback, useEffect, useRef, useState } from "react"
import type { HostKind } from "../../../host/features"
import type { SettingsTabId } from "../model/settings-catalogue"
import { isSettingsKey } from "../model/settings-keys"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

/**
 * Prototype: Settings as its own surface over the window. A short sidebar of
 * categories and, beside it, the chosen category's page in one centred
 * column: its masthead (the name set large, and its tabs when it has
 * several), then the tab's settings in grouped rows. What exists is
 * catalogued in `model/settings-catalogue.ts`; the pages are in
 * `settings-tabs.tsx`; the pieces they are built from, over the UI kit's, in
 * `settings-controls.tsx`.
 *
 * This module is the way in. The orchestration is `useSettingsSurface`; the
 * markup is `SettingsLayout`.
 */
const openEvent = "nessa:open-settings"
export const settingsClosedEvent = "nessa:close-settings"

/**
 * Opens Settings from anywhere in the window: on `tab` when one is named, as
 * where a sentence elsewhere sends the person ("Settings › Linked devices").
 */
export function openSettings(tab?: SettingsTabId, environment?: string) {
  window.dispatchEvent(
    new CustomEvent<SettingsOpening>(openEvent, { detail: { tab, environment } }),
  )
}

interface SettingsOpening {
  readonly tab?: SettingsTabId | undefined
  readonly environment?: string | undefined
}

const plainOpening: SettingsOpening = {}

interface SettingsHostProps {
  hostKind: HostKind
  browserSurface: boolean
}

/**
 * Whether Settings is open, and a way to close it: opened by `openSettings`
 * from anywhere, or ⌘,. The window holds this, so what lies under Settings
 * can be made inert while it is open.
 */
export function useSettingsOpening(): {
  open: boolean
  at: SettingsOpening
  close: () => void
} {
  const [open, setOpen] = useState(false)
  const [at, setAt] = useState(plainOpening)
  const close = useCallback(() => {
    setOpen(false)
    window.dispatchEvent(new CustomEvent(settingsClosedEvent))
  }, [])
  const openRef = useRef(open)
  useEffect(() => {
    openRef.current = open
  }, [open])
  useEffect(() => {
    const show = (event: Event) => {
      setAt(
        event instanceof CustomEvent
          ? ((event.detail as SettingsOpening | null) ?? plainOpening)
          : plainOpening,
      )
      setOpen(true)
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (isSettingsKey(event)) {
        event.preventDefault()
        if (event.repeat) return
        if (openRef.current) {
          const holder = document.activeElement?.closest(
            '[role="dialog"],[role="alertdialog"]',
          )
          if (holder && !holder.matches(".settings")) return
          close()
          return
        }
        setAt(plainOpening)
        setOpen(true)
      }
    }
    window.addEventListener(openEvent, show)
    window.addEventListener("keydown", onKeyDown)
    return () => {
      window.removeEventListener(openEvent, show)
      window.removeEventListener("keydown", onKeyDown)
    }
  }, [close])
  return { open, at, close }
}

/**
 * Settings over the window. Modal: the window under it is inert while it is
 * open (the window does that, from `useSettingsOpening`), and focus goes back
 * to what opened it when it closes — or, gone meanwhile, to what is in
 * front (`focusInFront`).
 */
export function SettingsHost({
  open,
  onClose,
  ...props
}: SettingsHostProps & {
  open: boolean
  tab?: unknown
  environment?: string | undefined
  onClose: () => void
}) {
  if (!open) return null
  return (
    <SurfaceBoundary place="overlay" onClose={onClose}>
      <Suspense fallback={null}>
        <settingsSurface.Surface {...props} onClose={onClose} />
      </Suspense>
    </SurfaceBoundary>
  )
}

export const settingsSurface = lazySurface("Settings", () => import("./settings-surface"))
