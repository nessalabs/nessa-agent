import { Suspense, useCallback, useEffect, useState } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import type { ViewerTarget } from "../../model/decisions-viewer"

const openEvent = "nessa:open-decisions"

export type DecisionTarget = ViewerTarget

export type IssueLink = (
  sessionId: string,
  askId: string,
) => { readonly label: string; readonly open: () => void } | null

export function openDecisions(target: DecisionTarget = {}) {
  window.dispatchEvent(new CustomEvent<DecisionTarget>(openEvent, { detail: target }))
}

export function useDecisionsOpening(): {
  open: boolean
  on: DecisionTarget | undefined
  close: () => void
} {
  const [opened, setOpened] = useState<{ on: DecisionTarget | undefined } | null>(null)
  useEffect(() => {
    const show = (event: Event) => {
      const asked: unknown = event instanceof CustomEvent ? event.detail : undefined
      setOpened({ on: targetOf(asked) })
    }
    window.addEventListener(openEvent, show)
    return () => window.removeEventListener(openEvent, show)
  }, [])
  const close = useCallback(() => setOpened(null), [])
  return { open: opened !== null, on: opened?.on, close }
}

function targetOf(asked: unknown): DecisionTarget | undefined {
  if (typeof asked !== "object" || asked === null) return undefined
  const { sessionId, askId, from } = asked as Record<string, unknown>
  return {
    sessionId: typeof sessionId === "string" ? sessionId : undefined,
    askId: typeof askId === "string" ? askId : undefined,
    ...(from === "chat" ? { from } : {}),
  }
}

export function DecisionsHost({
  open,
  on,
  onClose,
  title = "Needs you",
  issueLink,
}: {
  open: boolean
  on: DecisionTarget | undefined
  onClose: () => void
  title?: string
  issueLink?: IssueLink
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
        />
      </Suspense>
    </SurfaceBoundary>
  )
}

export const decisionsSurface = lazySurface("Decisions", () => import("./decisions-view"))
