import { Suspense, useCallback, useEffect, useState } from "react"
import type { HostKind } from "../../../../host/features"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import type { ViewerTarget } from "../../model/decisions-viewer"

export type DecisionTarget = ViewerTarget

export type IssueLink = (
  sessionId: string,
  askId: string,
) => { readonly label: string; readonly open: () => void } | null

export function openDecisions(target: DecisionTarget = {}) {
  desktopEventBus.emit("open-decisions", target)
}

export function useDecisionsOpening(): {
  open: boolean
  on: DecisionTarget | undefined
  close: () => void
} {
  const [opened, setOpened] = useState<{ on: DecisionTarget | undefined } | null>(null)
  useEffect(() => {
    const stopOpen = desktopEventBus.on("open-decisions", (target) => {
      setOpened({ on: target })
    })
    const stopLeave = desktopEventBus.on("show-workspace", () => setOpened(null))
    return () => {
      stopOpen()
      stopLeave()
    }
  }, [])
  const close = useCallback(() => setOpened(null), [])
  return { open: opened !== null, on: opened?.on, close }
}

export function DecisionsHost({
  open,
  on,
  onClose,
  title = "Decisions",
  issueLink,
  host,
  surface,
}: {
  open: boolean
  on: DecisionTarget | undefined
  onClose: () => void
  title?: string
  issueLink?: IssueLink
  host: HostKind
  surface: "browser" | "window"
}) {
  if (!open) return null
  return (
    <SurfaceBoundary place="overlay" onClose={onClose}>
      <Suspense fallback={null}>
        <decisionsSurface.Surface
          on={on}
          onClose={onClose}
          title={title}
          issueLink={issueLink}
          host={host}
          surface={surface}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}

export const decisionsSurface = lazySurface("Decisions", () => import("./decisions-view"))
