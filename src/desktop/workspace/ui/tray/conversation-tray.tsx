import { memo } from "react"
import {
  ComposerTray,
  ComposerTrayItems,
  ComposerTrayRow,
  ComposerTrayTrailing,
  TrayPanel,
  TrayPill,
} from "@nessa-ui/react/composer-tray"
import { PlanSteps, planProgress } from "@nessa-ui/react/plan-steps"
import { ProgressRing } from "@nessa-ui/react/progress-ring"
import { useRememberedTranscript } from "../../adapters/store/remembered-session"
import type { AgentPlan } from "../../model/agent-plan"
import "./conversation-tray.css"

const PLAN = "plan"

/**
 * The tray on top of a conversation's composer: what the chat has going on,
 * as pills, and the panel a pill opens. Today it holds the agent's plan. The
 * tray is keyed by the conversation, so a pill the person removed is back the
 * next time they open the chat. `jumpSlot` receives the row's right end, where
 * the transcript puts its way back to the latest while the tray shows.
 */
export const ConversationTray = memo(function ConversationTray({
  sessionId,
  jumpSlot,
}: {
  sessionId: string
  jumpSlot: (slot: HTMLDivElement | null) => void
}) {
  const plan = useRememberedTranscript(sessionId)?.plan
  if (!plan) return null
  return (
    <ComposerTray key={sessionId} className="workspace-tray" data-workspace-tray="">
      <ComposerTrayRow>
        <ComposerTrayItems label="This chat">
          <PlanPill plan={plan} />
        </ComposerTrayItems>
        <ComposerTrayTrailing ref={jumpSlot} />
      </ComposerTrayRow>
      <PlanPanel plan={plan} />
    </ComposerTray>
  )
})

function PlanPill({ plan }: { plan: AgentPlan }) {
  const progress = planProgress(plan.steps, plan.running)
  const stopped = progress.failed >= 0 && progress.live < 0
  return (
    <TrayPill
      value={PLAN}
      version={plan.version}
      state={
        stopped
          ? "attention"
          : progress.finished
            ? "done"
            : plan.running
              ? "live"
              : "quiet"
      }
      icon={
        <ProgressRing
          value={progress.settled}
          max={progress.total}
          live={progress.live >= 0}
          tone={stopped ? "failed" : "default"}
        />
      }
      count={`${progress.settled}/${progress.total}`}
      removeLabel="Remove plan from tray"
    >
      {progress.finished ? "Plan done" : stopped ? "Plan stopped" : "Plan"}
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
