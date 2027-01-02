import { agentChoice } from "../../onboarding/model/onboarding"
import { AgentMark } from "../../onboarding/ui/agent-mark"

export interface SwitchSide {
  readonly agent: string
  readonly modelName: string
}

export function PendingModelSwitch({
  from,
  to,
  className = "nessa-text-2 mb-2 gap-x-2 px-2.5 text-muted-foreground",
}: {
  from: SwitchSide
  to: SwitchSide
  className?: string
}) {
  return (
    <div
      className={`flex flex-wrap items-center justify-center gap-y-0.75 ${className}`}
      role="status"
      data-pending-model-switch
    >
      <span className="font-medium">Pending switch</span>
      <Side word="from" side={from} />
      <Side word="to" side={to} />
    </div>
  )
}

function Side({ word, side }: { word: string; side: SwitchSide }) {
  const known = agentChoice(side.agent)
  return (
    <span className="inline-flex min-w-0 items-center gap-1 wrap-anywhere [&_svg]:size-3.5">
      <span>{word}</span>
      {known ? <AgentMark id={known.id} name={known.name} /> : null}
      {side.modelName}
    </span>
  )
}
