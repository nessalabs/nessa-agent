import type { CSSProperties } from "react"
import { usePointerResize } from "../adapters/pointer-resize"
import { tooltip } from "./tooltip"
import "./resize-edge.css"

const keyStep = 16

export function ResizeEdge({
  label,
  axis = "x",
  className,
  style,
  onStart,
  onMove,
  onReset,
  value,
}: {
  label: string
  value: { readonly now: number; readonly min: number; readonly max: number }
  axis?: "x" | "y"
  className?: string
  style?: CSSProperties
  onStart: () => void
  onMove: (delta: number) => void
  onReset?: () => void
}) {
  const drag = usePointerResize(axis, { onStart, onMove })
  const [back, forward] =
    axis === "x" ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"]
  return (
    <div
      role="separator"
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      aria-label={label}
      aria-valuenow={Math.round(value.now)}
      aria-valuemin={Math.round(value.min)}
      aria-valuemax={Math.round(value.max)}
      tabIndex={0}
      className={className ? `desktop-resize-edge ${className}` : "desktop-resize-edge"}
      data-axis={axis}
      style={style}
      {...drag}
      onDoubleClick={onReset}
      {...(onReset ? tooltip(`${label} · double-click to even out`) : {})}
      onKeyDown={(event) => {
        const step = event.key === back ? -keyStep : event.key === forward ? keyStep : 0
        if (!step) return
        event.preventDefault()
        onStart()
        onMove(step)
      }}
    />
  )
}
