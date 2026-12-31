import { MiniView, MiniViewAction, MiniViewNote } from "@nessa-ui/react/mini-view"
import { PlanStepGlyph, PlanSteps, planProgress } from "@nessa-ui/react/plan-steps"
import { Check } from "lucide-react"
import { useCallback, useId, useRef, useState } from "react"
import type { AgentPlan, FigureView } from "../model"
import { NumberCard } from "./number-card"
import { planWords } from "./plan-words"
import "./agent-view.css"
import "./plan-card.css"

const MARKED_STEPS = 12

export function PlanCard({
  plan,
  answer,
}: {
  plan: AgentPlan | undefined
  answer?: FigureView
}) {
  const [open, setOpen] = useState(false)
  const [cameWithAnswer] = useState(answer !== undefined)
  const listId = useId()
  const hadFocus = useRef(false)
  const keepFocus = useCallback((button: HTMLButtonElement | null) => {
    if (!button) return
    const { activeElement, body } = button.ownerDocument
    if (hadFocus.current && activeElement === body) button.focus({ preventScroll: true })
    hadFocus.current = false
    return () => {
      hadFocus.current = button.ownerDocument.activeElement === button
    }
  }, [])
  if (!plan?.steps.length) return null
  const { place, step } = planWords(plan)
  const progress = planProgress(plan.steps, plan.running)
  const toggle = (words = "Show all") => (
    <MiniViewAction
      ref={keepFocus}
      size="small"
      emphasis="quiet"
      className="plan-card-toggle"
      aria-expanded={open}
      aria-controls={open ? listId : undefined}
      onClick={() => setOpen(!open)}
    >
      {open ? "Hide" : words}
    </MiniViewAction>
  )
  if (answer)
    return (
      <NumberCard
        viewId={answer.viewId}
        figure={answer.figure}
        arrives={!cameWithAnswer}
        data-plan={plan.turnId}
        data-plan-state="answered"
        action={toggle(plan.steps.length === 1 ? "1 step" : `${plan.steps.length} steps`)}
      >
        {open ? (
          <div id={listId}>
            <PlanSteps steps={plan.steps} running={plan.running} />
          </div>
        ) : null}
      </NumberCard>
    )
  if (progress.finished && !plan.running && !open)
    return (
      <div data-plan={plan.turnId} data-plan-state="over" className="plan-card-line">
        <Check strokeWidth={2.5} aria-hidden="true" />
        <span>{place}</span>
        {toggle()}
      </div>
    )
  if (!plan.running && !open)
    return (
      <MiniViewNote
        data-plan={plan.turnId}
        data-plan-state="over"
        className="plan-card agent-view-card"
        leading={
          <span className="plan-card-glyph">
            <PlanStepGlyph
              className="size-4"
              status={progress.failed >= 0 ? "failed" : "pending"}
            />
          </span>
        }
        title={place}
        detail={step}
        action={toggle()}
      />
    )
  return (
    <MiniView
      label="Plan"
      tone="blue"
      data-plan={plan.turnId}
      data-plan-state={plan.running ? "running" : "over"}
      className="plan-card agent-view-card agent-view"
    >
      <div
        role="progressbar"
        aria-label="Steps done"
        aria-valuemin={0}
        aria-valuemax={progress.total}
        aria-valuenow={progress.settled}
        className="plan-card-marks"
      >
        {progress.total <= MARKED_STEPS ? (
          plan.steps.map((each, index) => (
            <span
              key={index}
              data-mark={index === progress.live ? "live" : each.status}
              className="plan-card-mark"
            />
          ))
        ) : (
          <span className="plan-card-mark" data-mark="pending">
            <span
              className="plan-card-fill"
              style={{ transform: `scaleX(${progress.settled / progress.total})` }}
            />
          </span>
        )}
      </div>
      <div className="plan-card-head">
        <span className="plan-card-now">
          <span className="plan-card-place">{place}</span>
          {open || !step ? null : <span className="plan-card-step">{step}</span>}
        </span>
        {plan.steps.length > 1 || open ? toggle() : null}
      </div>
      {open ? (
        <div id={listId}>
          <PlanSteps steps={plan.steps} running={plan.running} />
        </div>
      ) : null}
    </MiniView>
  )
}
