import type { ReactNode } from "react"
import "./quiet-note.css"

/**
 * The one quiet line a view shows in place of what it cannot offer now:
 * work that is away, ended, read only, or a step that did not go through.
 */
export function QuietNote({
  status = true,
  children,
  ...data
}: {
  status?: boolean
  children: ReactNode
} & Record<`data-${string}`, string | boolean | undefined>) {
  return (
    <p className="desktop-quiet-note" role={status ? "status" : undefined} {...data}>
      {children}
    </p>
  )
}
