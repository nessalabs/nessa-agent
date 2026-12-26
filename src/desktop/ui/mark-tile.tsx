import type { CSSProperties, ReactNode } from "react"
import "./mark-tile.css"

export function MarkTile({
  children,
  size = "md",
  tint,
}: {
  children: ReactNode
  size?: "sm" | "md" | "lg" | "xl"
  tint?: string
}) {
  return (
    <span
      className="mark-tile"
      data-size={size}
      data-tinted={tint === undefined ? undefined : ""}
      style={tint === undefined ? undefined : ({ "--mark-tint": tint } as CSSProperties)}
      aria-hidden="true"
    >
      {children}
    </span>
  )
}
