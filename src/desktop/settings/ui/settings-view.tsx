import { Suspense, useCallback, useEffect, useRef, useState } from "react"
import type { HostKind } from "../../../host/features"
import { isMac } from "../../adapters/platform"
import { matchesChord } from "../../model/keyboard"
import { isSettingsTab, type SettingsTabId } from "../model/settings-catalogue"
import { settingsChord } from "../model/settings-keys"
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
 * Opened from "nessa Studio" at the foot of the app's sidebar (or ⌘,, which
 * closes it again); in
 * Settings that same place reads "nessa Studio" with a back chevron, and
 * returns to the app. The sidebar toggle sits where the app's does and ⌘B
 * works the same; with the sidebar hidden, a back chevron beside the toggle
 * is the way out. Esc does not close Settings.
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
export function openSettings(tab?: SettingsTabId) {
  window.dispatchEvent(
    new CustomEvent<SettingsTabId | undefined>(openEvent, { detail: tab }),
  )
}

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
  /** The tab it was opened on, when one was named. */
  tab: SettingsTabId | undefined
  close: () => void
} {
  const [open, setOpen] = useState(false)
  const [tab, setTab] = useState<SettingsTabId | undefined>(undefined)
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
      // Only a tab Settings has: anything else — a click's event handed on
      // as the tab, say — opens it where it opens by default, rather than
      // throwing as it renders and taking the window with it.
      const asked = event instanceof CustomEvent ? event.detail : undefined
      setTab(isSettingsTab(asked) ? asked : undefined)
      setOpen(true)
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (matchesChord(event, settingsChord, isMac)) {
        event.preventDefault()
        if (event.repeat) return
        // ⌘, again goes back to where Settings was opened from, unless a
        // dialog open over Settings has the keyboard.
        if (openRef.current) {
          const holder = document.activeElement?.closest(
            '[role="dialog"],[role="alertdialog"]',
          )
          if (holder && !holder.matches(".settings")) return
          close()
          return
        }
        setTab(undefined)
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
  return { open, tab, close }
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
}: SettingsHostProps & { open: boolean; tab?: SettingsTabId; onClose: () => void }) {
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
