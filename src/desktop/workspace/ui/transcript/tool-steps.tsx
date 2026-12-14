import { KeptState, useKeptState } from "@nessa-ui/react/lib/kept-state"
import { ToolTrace, type ToolTraceStep } from "@nessa-ui/react/tool-trace"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { stepActive, type StepKind, type StepPart } from "../../model/transcript"
import { WithChats } from "./chat-pill"
import { useSiteIcon } from "./site-icon"

const stepIcons: Record<StepKind, DesktopIconRole> = {
  read: "file",
  edit: "edit",
  run: "terminal",
  search: "search",
}

export function ToolSteps({
  steps,
  settled = false,
}: {
  steps: readonly StepPart[]
  settled?: boolean
}) {
  const [open, setOpen] = useKeptState("tool-steps:open", !settled)
  const [wasSettled, setWasSettled] = useKeptState("tool-steps:settled", settled)
  if (settled !== wasSettled) {
    setWasSettled(settled)
    if (settled) setOpen(false)
  }
  const trace = (
    <ToolTrace
      className="workspace-work"
      status={settled ? "complete" : "running"}
      open={open}
      onOpenChange={setOpen}
      steps={steps.map((step, index) => traceStep(step, index, steps.length, settled))}
      renderText={chatsIn}
    />
  )
  const parents = steps
    .map((parent, stepIndex) => ({ parent, stepIndex }))
    .filter(({ parent }) => Boolean(parent.steps?.length || parent.stepsCut))
  const seenIds = new Map<string, number>()
  const keyedParents = parents.map(({ parent, stepIndex }, parentIndex) => {
    let stateKey: string
    if (parent.id) {
      const seen = seenIds.get(parent.id) ?? 0
      seenIds.set(parent.id, seen + 1)
      stateKey = seen === 0 ? `id:${parent.id}` : `id:${parent.id}:${seen}`
    } else {
      stateKey = `idx:${stepIndex}`
    }
    return { parent, parentIndex, stateKey }
  })
  return (
    <div className="flex flex-col gap-1">
      {trace}
      {open
        ? keyedParents.map(({ parent, parentIndex, stateKey }) => {
            const nestedSteps = parent.steps ?? []
            return (
              <div
                key={stateKey}
                data-subagent-steps={parent.id ?? `parent-${parentIndex}`}
                className="ms-4 border-s border-hairline ps-2.5"
              >
                {nestedSteps.length > 0 ? (
                  <KeptState name={`subagent-tools:${stateKey}`}>
                    <SubagentSteps
                      label={parent.label}
                      steps={nestedSteps}
                      stepsCut={parent.stepsCut === true}
                      settled={settled}
                    />
                  </KeptState>
                ) : (
                  <p className="m-0 py-0.5 font-sans nessa-text-2 text-muted-foreground">
                    {parent.label}: subagent steps omitted
                  </p>
                )}
              </div>
            )
          })
        : null}
    </div>
  )
}

function SubagentSteps({
  label,
  steps,
  stepsCut,
  settled,
}: {
  label: string
  steps: readonly StepPart[]
  stepsCut: boolean
  settled: boolean
}) {
  const childSettled = settled || !steps.some(stepActive)
  const [open, setOpen] = useKeptState("subagent-steps:open", true)
  const count = steps.length
  const summary = `${label}: ${count}${stepsCut ? "+" : ""} ${count === 1 && !stepsCut ? "step" : "steps"}`
  return (
    <ToolTrace
      className="workspace-subagent-work"
      status={childSettled ? "complete" : "running"}
      summary={summary}
      open={open}
      onOpenChange={setOpen}
      steps={steps.map((step, index) =>
        traceStep(step, index, steps.length, childSettled),
      )}
      renderText={chatsIn}
    />
  )
}

const chatsIn = (text: string) => <WithChats text={text} still />

/**
 * A step as the trace draws it. A step that says nothing of its status is
 * finished once its turn is; while the turn runs, the last such step is the
 * one at work.
 */
function traceStep(
  step: StepPart,
  index: number,
  count: number,
  settled: boolean,
): ToolTraceStep {
  const status =
    step.status ?? (!settled && index === count - 1 ? "running" : "completed")
  return {
    id: step.id ?? `step-${index}`,
    label: step.label,
    ...(step.detail ? { detail: step.detail } : {}),
    icon: <StepIcon step={step} />,
    status,
    strong: step.step === "run" || step.step === "edit",
    ...(step.startedAtMs !== undefined ? { startedAtMs: step.startedAtMs } : {}),
    ...(step.endedAtMs !== undefined ? { endedAtMs: step.endedAtMs } : {}),
    ...(step.added !== undefined ? { added: step.added } : {}),
    ...(step.removed !== undefined ? { removed: step.removed } : {}),
    ...(step.diff ? { diff: step.diff } : {}),
    ...(step.input !== undefined ? { input: step.input } : {}),
    ...(step.output !== undefined ? { output: step.output } : {}),
  }
}

/**
 * A step's icon: its kind's, or — for a step on a web page, such as a fetch
 * — that site's own icon once it has loaded, the kind's standing in until
 * then and wherever the site has none. The site's icon comes from the
 * composed `SiteIcon`; without one, the kind's icon is all there is.
 */
function StepIcon({ step }: { step: StepPart }) {
  const siteIcon = useSiteIcon()
  const icon = <DesktopIcon name={stepIcons[step.step]} />
  return siteIcon && step.detail && /^https?:\/\//i.test(step.detail)
    ? siteIcon({ href: step.detail, fallback: icon })
    : icon
}
