import { Suspense, useCallback, useEffect, useRef, useState } from "react"
import type { HostKind } from "../../../host/features"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import type { SettingsTabId } from "../model/settings-catalogue"
import { isSettingsKey } from "../model/settings-keys"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

export function openSettings(tab?: SettingsTabId, environment?: string) {
  desktopEventBus.emit("open-settings", { tab, environment })
}

export interface SettingsOpening {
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
    desktopEventBus.emit("close-settings")
  }, [])
  const openRef = useRef(open)
  useEffect(() => {
    openRef.current = open
  }, [open])
  useEffect(() => {
    const stopOpen = desktopEventBus.on("open-settings", (opening) => {
      setAt(opening ?? plainOpening)
      setOpen(true)
    })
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
    window.addEventListener("keydown", onKeyDown)
    return () => {
      stopOpen()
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
