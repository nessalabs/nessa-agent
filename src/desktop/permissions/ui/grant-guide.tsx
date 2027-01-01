import { useRef, useState, type PointerEvent as ReactPointerEvent } from "react"
import { GradientSurface } from "@nessa-ui/react/gradient-surface"
import nessaAvatar from "./nessa-avatar-red.svg"
import type { GuideDragPicture, GuideStage, GuideView } from "../../../host"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import { guideSentence, permissionHolder } from "../model/permissions"
import { dragPicture, type PillPicture } from "./drag-picture"
import "./grant.css"

const DRAG_AFTER = 3
const CARD_GROUND = ["#141416"] as const

interface Press {
  readonly x: number
  readonly y: number
  readonly inX: number
  readonly inY: number
  readonly pill: PillPicture | null
}

function useSettle(stage: GuideStage): number {
  const [seen, setSeen] = useState({ stage, settles: 0 })
  if (seen.stage !== stage) {
    const back = seen.stage === "dragging" && stage !== "granted"
    setSeen({ stage, settles: back ? seen.settles + 1 : seen.settles })
  }
  return seen.settles
}

export function NessaPill({ app, granted }: { app: string; granted: boolean }) {
  return (
    <>
      <span className="grant-avatar">
        <img src={nessaAvatar} alt="" draggable={false} />
        {granted ? (
          <span className="grant-check" aria-hidden="true">
            <DesktopIcon name="check" />
          </span>
        ) : null}
      </span>
      <span className="grant-name">{app}</span>
    </>
  )
}

export function GuideCard({
  app: nessa,
  view,
  paint,
  onDrag,
  onClose,
}: {
  app: string
  view: GuideView
  paint: (chip: HTMLElement) => PillPicture | null
  onDrag: (picture: GuideDragPicture | null) => void
  onClose: () => void
}) {
  const pressed = useRef<Press | null>(null)
  const settles = useSettle(view.stage)
  const app = permissionHolder(view.permission, nessa)
  const sentence = guideSentence(view.permission, view.stage, app)
  const draggable = view.stage === "waiting" || view.stage === "dropped"
  const moved = (event: ReactPointerEvent<HTMLElement>) => {
    const from = pressed.current
    if (!from || (event.buttons & 1) === 0) return
    if (Math.hypot(event.clientX - from.x, event.clientY - from.y) < DRAG_AFTER) return
    pressed.current = null
    onDrag(from.pill && dragPicture({ x: from.inX, y: from.inY }, from.pill))
  }
  return (
    <GradientSurface
      className="grant-card"
      role="dialog"
      aria-label={sentence}
      data-stage={view.stage}
      data-permission={view.permission}
      colors={CARD_GROUND}
      pattern="none"
      grain={0.9}
    >
      <div className="grant-card-body">
        <div
          className="grant-slot"
          data-empty={view.stage === "dragging" ? "true" : undefined}
        >
          <div
            className="grant-chip"
            role="img"
            aria-label={app}
            data-draggable={draggable ? "true" : undefined}
            data-settle={settles === 0 ? undefined : settles % 2 === 1 ? "a" : "b"}
            onPointerDown={(event) => {
              if (event.button !== 0 || !draggable) return
              const box = event.currentTarget.getBoundingClientRect()
              pressed.current = {
                x: event.clientX,
                y: event.clientY,
                inX: event.clientX - box.left,
                inY: event.clientY - box.top,
                pill: paint(event.currentTarget),
              }
            }}
            onPointerMove={moved}
            onPointerLeave={moved}
            onPointerUp={() => (pressed.current = null)}
            onPointerCancel={() => (pressed.current = null)}
          >
            <NessaPill app={app} granted={view.stage === "granted"} />
          </div>
        </div>
        <p className="grant-sentence" aria-live="polite">
          {sentence}
        </p>
        <IconButton
          className="grant-close"
          icon="close"
          label="Close"
          size="xs"
          shape="pill"
          onClick={onClose}
        />
      </div>
    </GradientSurface>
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
