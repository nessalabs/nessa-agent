import { Suspense, useCallback, useEffect, useRef, useState } from "react"
import type { HostKind } from "../../../host/features"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import type { SettingId, SettingsTabId } from "../model/settings-catalogue"
import { isSettingsKey } from "../model/settings-keys"
import { OverOpenDialog } from "./over-open-dialog"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

export function openSettings(
  tab?: SettingsTabId,
  environment?: string,
  setting?: SettingId,
) {
  desktopEventBus.emit("open-settings", { tab, environment, setting })
}

export const openCloudBoxes = () => openSettings("devices")

export function openSettingsAbout(about: string): Promise<boolean> {
  return new Promise((onAbout) =>
    desktopEventBus.emit("open-settings", { about, onAbout }),
  )
}

export interface SettingsOpening {
  readonly tab?: SettingsTabId | undefined
  readonly environment?: string | undefined
  readonly setting?: SettingId | undefined
  readonly about?: string | undefined
  readonly onAbout?: ((found: boolean) => void) | undefined
}

const plainOpening: SettingsOpening = {}

interface SettingsHostProps {
  hostKind: HostKind
  browserSurface: boolean
}

export function useSettingsOpening(): {
  open: boolean
  at: SettingsOpening
  opened: number
  close: () => void
} {
  const [open, setOpen] = useState(false)
  const [{ at, opened }, setOpening] = useState({ at: plainOpening, opened: 0 })
  const unanswered = useRef<SettingsOpening["onAbout"]>(undefined)
  const openAt = useCallback((at: SettingsOpening) => {
    unanswered.current?.(false)
    unanswered.current = at.onAbout
    setOpening((last) => ({ at, opened: last.opened + 1 }))
    setOpen(true)
  }, [])
  const close = useCallback(() => {
    unanswered.current?.(false)
    unanswered.current = undefined
    setOpen(false)
    desktopEventBus.emit("close-settings")
  }, [])
  const openRef = useRef(open)
  useEffect(() => {
    openRef.current = open
  }, [open])
  useEffect(() => {
    const stopOpen = desktopEventBus.on("open-settings", (opening) => {
      openAt(opening ?? plainOpening)
    })
    const stopLeave = desktopEventBus.on("show-workspace", () => {
      if (openRef.current) close()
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
        openAt(plainOpening)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => {
      stopOpen()
      stopLeave()
      window.removeEventListener("keydown", onKeyDown)
    }
  }, [close, openAt])
  return { open, at, opened, close }
}

export function SettingsHost({
  open,
  opened,
  onClose,
  ...props
}: SettingsHostProps & {
  open: boolean
  opened?: number
  tab?: unknown
  environment?: string | undefined
  setting?: SettingId | undefined
  about?: string | undefined
  onAbout?: SettingsOpening["onAbout"]
  onClose: () => void
}) {
  if (!open) return null
  return (
    <OverOpenDialog>
      <SurfaceBoundary place="overlay" onClose={onClose}>
        <Suspense fallback={null}>
          <settingsSurface.Surface key={opened} {...props} onClose={onClose} />
        </Suspense>
      </SurfaceBoundary>
    </OverOpenDialog>
  )
}

export const settingsSurface = lazySurface("Settings", () => import("./settings-surface"))
