import type { ReactNode } from "react"
import "./mark-tile.css"

export function MarkTile({ children }: { children: ReactNode }) {
  return (
    <span className="mark-tile" aria-hidden="true">
      {children}
    </span>
  )
}
