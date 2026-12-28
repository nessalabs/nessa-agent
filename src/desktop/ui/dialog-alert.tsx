import type { ReactNode } from "react"
import "./dialog-alert.css"

export function DialogAlert({
  children,
  ...data
}: {
  children: ReactNode
  id?: string
  [data: `data-${string}`]: string | undefined
}) {
  return (
    <p role="alert" className="desktop-dialog-alert" {...data}>
      {children}
    </p>
  )
}
