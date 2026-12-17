import { createContext, useContext, type ReactNode } from "react"
import { noValue, type Evaluations } from "../../../model/dashboard/evaluate"
import { resultOf, sameTarget, type TraceTarget } from "../../../model/dashboard/trace"

export interface TraceReach {
  readonly evaluations: Evaluations
  readonly shown: TraceTarget | undefined
  readonly open: (target: TraceTarget) => void
  readonly drill: (target: TraceTarget) => void
}

const Reach = createContext<TraceReach | undefined>(undefined)

export const TraceProvider = Reach.Provider

export function useTraceReach(): TraceReach {
  const reach = useContext(Reach)
  if (!reach) throw new Error("A traced number needs a dashboard around it")
  return reach
}

export function Traced({
  target,
  label,
  className,
  children,
}: {
  target: TraceTarget
  label: string
  className?: string
  children?: ReactNode
}) {
  const { evaluations, shown, open } = useTraceReach()
  const result = resultOf(evaluations, target)
  if (result === undefined) return <span className={className}>{noValue}</span>
  const pressed = shown !== undefined && sameTarget(shown, target)
  return (
    <button
      type="button"
      className={className ?? "dashboard-number"}
      data-traced={
        target.part === undefined ? target.metric : `${target.metric}:${target.part}`
      }
      aria-pressed={pressed}
      data-empty={children === undefined && result === noValue ? "" : undefined}
      aria-label={`${label}, ${result}. Show where it comes from`}
      onClick={() => open(target)}
    >
      {children ?? result}
    </button>
  )
}
