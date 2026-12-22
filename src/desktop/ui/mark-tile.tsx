import type { ReactNode } from "react"
import "./mark-tile.css"

export function MarkTile({
  children,
  size = "md",
}: {
  children: ReactNode
  size?: "md" | "lg"
}) {
  return (
    <span className="mark-tile" data-size={size} aria-hidden="true">
      {children}
    </span>
  )
}
