import type { ReactNode } from "react"
import { statusLabels } from "../../model/session-groups"
import { useSettledWorking } from "./use-settled-working"

export function WorkingWords({
  working,
  settled = false,
  spoken = false,
  children,
}: {
  working: boolean
  settled?: boolean
  spoken?: boolean
  children: ReactNode
}) {
  const lasting = useSettledWorking(working && !settled)
  const shown = settled ? working : lasting
  if (!shown) return <>{children}</>
  return (
    <>
      <span className="workspace-shimmer" data-working="">
        {children}
      </span>
      {spoken ? <span className="workspace-spoken"> {statusLabels.running}</span> : null}
    </>
  )
}
