import { memo, useCallback, useEffect, useRef, useState, type PointerEvent } from "react"
import {
  ComposerTray,
  ComposerTrayItems,
  ComposerTrayRow,
  ComposerTrayTrailing,
  TrayPanel,
  TrayPill,
} from "@nessa-ui/react/composer-tray"
import {
  PlanStepGlyph,
  PlanSteps,
  planProgress,
  planStatus,
} from "@nessa-ui/react/plan-steps"
import { useRememberedTranscript } from "../../adapters/store/remembered-session"
import type { AgentPlan } from "../../../../conversation"
import { planPillAction } from "../../model/plan-sighting"
import { usePlanSight } from "../transcript/plan-in-chat"
import "./chat-tray.css"

const PLAN = "plan"

export const ChatTray = memo(function ChatTray({
  sessionId,
  jumpSlot,
}: {
  sessionId: string
  jumpSlot: (slot: HTMLDivElement | null) => void
}) {
  const plan = useRememberedTranscript(sessionId)?.plan
  const { sighting, reveal } = usePlanSight()
  const action = planPillAction(sighting)
  const floats = plan !== undefined && action === "float"
  const hover = useHoverOpen(floats ? sessionId : null)
  if (!plan) return null
  return (
    <ComposerTray
      key={sessionId}
      className="workspace-tray"
      data-workspace-tray=""
      data-empty={action === "hidden" ? "" : undefined}
      data-plan-sight={sighting.card === null ? "none" : sighting.seen}
      open={hover.open}
      onOpenChange={hover.set}
      onPointerEnter={hover.stay}
      onPointerLeave={hover.leave}
    >
      <ComposerTrayRow>
        <ComposerTrayItems label="This chat">
          {action !== "hidden" ? (
            <PlanPill
              plan={plan}
              opens={floats}
              onSelect={floats ? undefined : () => void reveal()}
              onPointerEnter={floats ? hover.enter : undefined}
              onPointerLeave={floats ? hover.pass : undefined}
              onClick={hover.pin}
            />
          ) : null}
        </ComposerTrayItems>
        <ComposerTrayTrailing ref={jumpSlot} />
      </ComposerTrayRow>
      {floats ? <PlanPanel plan={plan} /> : null}
    </ComposerTray>
  )
})

const HOVER_OPEN_MS = 150
const HOVER_CLOSE_MS = 250

function useHoverOpen(scope: string | null) {
  const [open, setOpen] = useState<string | null>(null)
  const [openScope, setOpenScope] = useState(scope)
  const byHover = useRef(false)
  const timer = useRef<number | undefined>(undefined)
  const cancel = useCallback(() => {
    window.clearTimeout(timer.current)
    timer.current = undefined
  }, [])
  if (openScope !== scope) {
    setOpenScope(scope)
    setOpen(null)
  }
  useEffect(() => {
    byHover.current = false
    return cancel
  }, [cancel, scope])
  const set = useCallback(
    (value: string | null) => {
      cancel()
      byHover.current = false
      setOpen(value)
    },
    [cancel],
  )
  const enter = useCallback(
    (event: PointerEvent) => {
      if (event.pointerType !== "mouse") return
      cancel()
      timer.current = window.setTimeout(() => {
        setOpen((was) => {
          if (was === null) byHover.current = true
          return PLAN
        })
      }, HOVER_OPEN_MS)
    },
    [cancel],
  )
  const stay = useCallback(() => {
    if (byHover.current) cancel()
  }, [cancel])
  const leave = useCallback(
    (event: PointerEvent) => {
      if (event.pointerType !== "mouse") return
      cancel()
      if (!byHover.current) return
      timer.current = window.setTimeout(() => {
        byHover.current = false
        setOpen(null)
      }, HOVER_CLOSE_MS)
    },
    [cancel],
  )
  const pin = useCallback(
    (event: { preventDefault: () => void }) => {
      cancel()
      if (!byHover.current) return
      byHover.current = false
      event.preventDefault()
    },
    [cancel],
  )
  const pass = useCallback(() => {
    if (open === null) cancel()
  }, [cancel, open])
  return { open, set, enter, pass, stay, leave, pin }
}

function PlanPill({
  plan,
  opens,
  onSelect,
  onPointerEnter,
  onPointerLeave,
  onClick,
}: {
  plan: AgentPlan
  opens: boolean
  onSelect: (() => void) | undefined
  onPointerEnter: ((event: PointerEvent) => void) | undefined
  onPointerLeave: (() => void) | undefined
  onClick: (event: { preventDefault: () => void }) => void
}) {
  const progress = planProgress(plan.steps, plan.running)
  const status = planStatus(plan.steps, plan.running)
  return (
    <TrayPill
      value={PLAN}
      version={plan.version}
      opens={opens}
      onSelect={onSelect}
      onPointerEnter={onPointerEnter}
      onPointerLeave={onPointerLeave}
      onClick={onClick}
      state={
        status === "failed"
          ? "attention"
          : status === "done"
            ? "done"
            : status === "in_progress"
              ? "live"
              : "quiet"
      }
      icon={<PlanStepGlyph status={status} className="size-3.5" />}
      count={`${progress.settled}/${progress.total}`}
      removeLabel="Remove plan from tray"
    >
      {status === "done" ? "Plan done" : status === "failed" ? "Plan stopped" : "Plan"}
    </TrayPill>
  )
}

function PlanPanel({ plan }: { plan: AgentPlan }) {
  const progress = planProgress(plan.steps, plan.running)
  return (
    <TrayPanel
      value={PLAN}
      title={progress.finished ? `Plan done · ${progress.total} steps` : "Plan"}
      count={progress.finished ? undefined : `${progress.settled} of ${progress.total}`}
    >
      <PlanSteps steps={plan.steps} running={plan.running} />
    </TrayPanel>
  )
}
