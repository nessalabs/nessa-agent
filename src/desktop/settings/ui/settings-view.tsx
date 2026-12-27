import { Suspense, useCallback, useEffect, useRef, useState } from "react"
import type { HostKind } from "../../../host/features"
import type { SettingsTabId } from "../model/settings-catalogue"
import { isSettingsKey } from "../model/settings-keys"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

const openEvent = "nessa:open-settings"
export const settingsClosedEvent = "nessa:close-settings"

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
