import type { ReactNode } from "react"
import "./quiet-note.css"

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
