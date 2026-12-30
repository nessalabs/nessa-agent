import {
  memo,
  Suspense,
  useLayoutEffect,
  useRef,
  useState,
  type ComponentProps,
} from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { PANEL_MAX_WIDTH, PANEL_MIN_WIDTH } from "../../../model/right-panel"
import { IconButton } from "../../../ui/icon-button"
import { ResizeEdge } from "../../../ui/resize-edge"
import {
  chatPanelAttribute,
  focusInFront,
  performanceFocusClock,
} from "../../adapters/dom/focus"
import { useParkedAfterSlide } from "../../adapters/dom/parked"
import { useWorkspaceFrame } from "../workspace-frame"
import type { PanelContent } from "./panel-content"
import "./right-panel.css"

const panelContentSurface = lazySurface<ComponentProps<typeof PanelContent>>(
  "Panel",
  () => import("./panel-content").then((module) => ({ default: module.PanelContent })),
)

export const PANEL_ID = "workspace-panel"

export function PanelToggle({
  shown,
  onToggle,
}: {
  shown: boolean
  onToggle: () => void
}) {
  const frame = useWorkspaceFrame()
  return (
    <IconButton
      icon="panelRight"
      label={`${shown ? "Hide" : "Show"} Panel`}
      shortcut={frame.shortcut("togglePanel")}
      aria-expanded={shown}
      aria-controls={PANEL_ID}
      onClick={onToggle}
    />
  )
}

export function PanelMaximize({
  maximized,
  onToggle,
}: {
  maximized: boolean
  onToggle: () => void
}) {
  return (
    <IconButton
      icon={maximized ? "restore" : "maximize"}
      label={maximized ? "Restore panel" : "Expand panel"}
      shortcut={maximized ? "Esc" : undefined}
      aria-pressed={maximized}
      aria-controls={PANEL_ID}
      onClick={onToggle}
    />
  )
}

export const WorkspacePanel = memo(function WorkspacePanel({
  open,
  maximized,
  hidden,
  width,
  onDragStart,
  onDragMove,
}: {
  open: boolean
  maximized: boolean
  hidden: boolean
  width: number
  onDragStart: () => void
  onDragMove: (delta: number) => void
}) {
  const [opened, setOpened] = useState(open)
  if (open && !opened) setOpened(true)
  const panel = useRef<HTMLElement>(null)
  const parked = useParkedAfterSlide(panel, !open, "[data-spare-held]")
  const holds = useRef(false)
  const covering = maximized && !hidden
  useLayoutEffect(() => {
    if (covering && !panel.current?.contains(document.activeElement))
      panel.current?.focus()
  }, [covering])
  useLayoutEffect(() => {
    if (open || !holds.current) return
    holds.current = false
    const scope = panel.current?.closest<HTMLElement>("[data-workspace]")
    if (scope) return focusInFront(scope, performanceFocusClock)
  }, [open])
  return (
    <>
      {open && !maximized ? (
        <ResizeEdge
          label="Resize panel"
          className="workspace-panel-edge"
          value={{ now: width, min: PANEL_MIN_WIDTH, max: PANEL_MAX_WIDTH }}
          onStart={onDragStart}
          onMove={onDragMove}
        />
      ) : null}
      <aside
        ref={panel}
        id={PANEL_ID}
        className="workspace-panel"
        aria-label="Panel"
        tabIndex={-1}
        data-flip="slide"
        data-flip-docked="right"
        data-flip-id="panel"
        data-maximized={maximized || undefined}
        data-parked={parked || undefined}
        {...{ [chatPanelAttribute]: "" }}
        inert={!open || undefined}
        aria-hidden={!open || undefined}
        onFocus={() => {
          holds.current = true
        }}
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null))
            holds.current = false
        }}
      >
        {opened ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <panelContentSurface.Surface open={open} />
            </Suspense>
          </SurfaceBoundary>
        ) : null}
      </aside>
    </>
  )
})
