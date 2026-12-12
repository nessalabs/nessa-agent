import { memo } from "react"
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
import type { AgentPlan } from "../../model/agent-plan"
import { planPillShows, planPlaced } from "../../model/plan-sighting"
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
  const transcript = useRememberedTranscript(sessionId)
  const plan = transcript?.plan
  const placed = planPlaced(transcript?.messages ?? [])
  const { sighting, reveal } = usePlanSight()
  if (!plan) return null
  const pill = planPillShows(true, placed, sighting)
  return (
    <ComposerTray key={sessionId} className="workspace-tray" data-workspace-tray="">
      <ComposerTrayRow>
        <ComposerTrayItems label="This chat">
          {pill ? (
            <PlanPill
              plan={plan}
              opens={!placed}
              onSelect={placed ? () => void reveal() : undefined}
            />
          ) : null}
        </ComposerTrayItems>
        <ComposerTrayTrailing ref={jumpSlot} />
      </ComposerTrayRow>
      {pill && !placed ? <PlanPanel plan={plan} /> : null}
    </ComposerTray>
  )
})

function PlanPill({
  plan,
  opens,
  onSelect,
}: {
  plan: AgentPlan
  opens: boolean
  onSelect: (() => void) | undefined
}) {
  const progress = planProgress(plan.steps, plan.running)
  const status = planStatus(plan.steps, plan.running)
  return (
    <TrayPill
      value={PLAN}
      version={plan.version}
      opens={opens}
      onSelect={onSelect}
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
