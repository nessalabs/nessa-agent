import { useRef, type PointerEvent as ReactPointerEvent } from "react"
import nessaMark from "../../../../src-tauri/icons/nessa-icon.svg"
import type { GuideView } from "../../../host"
import { DesktopIcon } from "../../ui/icons"
import { guideWords } from "../model/permissions"
import "./grant.css"

const DRAG_AFTER = 3

export function GuideCard({
  view,
  onDrag,
  onClose,
}: {
  view: GuideView
  onDrag: () => void
  onClose: () => void
}) {
  const pressed = useRef<{ x: number; y: number } | null>(null)
  const words = guideWords(view.permission, view.stage, view.takesEffect)
  const draggable = view.stage === "waiting" || view.stage === "dropped"
  const moved = (event: ReactPointerEvent) => {
    const from = pressed.current
    if (!from || (event.buttons & 1) === 0) return
    if (Math.hypot(event.clientX - from.x, event.clientY - from.y) < DRAG_AFTER) return
    pressed.current = null
    onDrag()
  }
  return (
    <div
      className="grant-card"
      role="dialog"
      aria-label={words.title}
      data-stage={view.stage}
      data-permission={view.permission}
    >
      <div
        className="grant-badge"
        role="img"
        aria-label="Nessa"
        data-draggable={draggable ? "true" : undefined}
        onPointerDown={(event) => {
          if (event.button !== 0 || !draggable) return
          pressed.current = { x: event.clientX, y: event.clientY }
        }}
        onPointerMove={moved}
        onPointerLeave={moved}
        onPointerUp={() => (pressed.current = null)}
        onPointerCancel={() => (pressed.current = null)}
      >
        <img src={nessaMark} alt="" draggable={false} />
        {view.stage === "granted" ? (
          <span className="grant-badge-check" aria-hidden="true">
            <DesktopIcon name="check" />
          </span>
        ) : null}
      </div>
      <div className="grant-words" aria-live="polite">
        <span className="grant-title">{words.title}</span>
        <span className="grant-hint">{words.hint}</span>
      </div>
      <button type="button" className="grant-close" aria-label="Close" onClick={onClose}>
        <DesktopIcon name="close" />
      </button>
    </div>
  )
}

export function DropTarget({ view }: { view: GuideView }) {
  if (view.target === "hidden") return null
  return (
    <div className="grant-target" data-target={view.target} aria-hidden="true">
      <span className="grant-target-pill">Drop here</span>
    </div>
  )
}
