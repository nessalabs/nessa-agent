import * as React from "react"
import {
  AgentActivity,
  AgentActivityCue,
  AgentActivityTrigger,
} from "@nessa-ui/react/agent-activity"
import {
  Sheet,
  SheetHandle,
  SheetHeader,
  SheetTitle,
  SheetExpand,
  SheetAction,
  SheetBody,
} from "@nessa-ui/react/sheet"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import type { WorkStep } from "./agent-transcript-view"
import { watchSheetGrowth } from "./sheet-growth"

const WorkSteps = React.lazy(() => import("./work-steps"))

export type Work = { work: WorkStep[]; running: boolean }

export function workSummary({ work, running }: Work) {
  const tools = work.flatMap((step) => (step.tool ? [step.tool] : []))
  if (running) return tools.length ? "Running" : "Thinking"
  if (!tools.length) return work.length ? "Thought" : ""
  const count = `${tools.length} tool${tools.length === 1 ? "" : "s"}`
  const ran = tools.some((tool) => tool.status === "stopped") ? count : `Ran ${count}`
  const read = tools.filter((tool) => tool.kind === "file_read").length
  const wrote = tools.filter((tool) => tool.kind === "file_edit").length
  const bits = [read && `${read} read`, wrote && `${wrote} written`].filter(Boolean)
  return bits.length ? `${ran} · ${bits.join(", ")}` : ran
}
export function WorkActivity({
  work,
  running,
  seed,
  expanded,
  sheetId,
  onOpen,
}: Work & {
  seed: string
  expanded: boolean
  sheetId: string
  onOpen: () => void
}) {
  const label = workSummary({ work, running })
  if (!label) return null
  return (
    <AgentActivity status={running ? "running" : "complete"}>
      {running ? (
        <AgentActivityCue>{label}</AgentActivityCue>
      ) : (
        <AgentActivityTrigger
          icon={<RandomAvatar seed={seed} className="size-4" />}
          aria-expanded={expanded}
          aria-controls={expanded ? sheetId : undefined}
          onClick={onOpen}
        >
          {label}
        </AgentActivityTrigger>
      )}
    </AgentActivity>
  )
}
function useGrowingSheet() {
  const ref = React.useRef<HTMLDivElement>(null)
  React.useEffect(() => {
    const content = ref.current
    const panel = content?.closest('[data-slot="sheet-panel"]')
    if (!content || !(panel instanceof HTMLElement)) return
    return watchSheetGrowth(content, panel)
  }, [])
  return ref
}

export function WorkDetails({
  work,
  running,
  sheetId,
  onClose,
}: Work & { sheetId: string; onClose: () => void }) {
  const growing = useGrowingSheet()
  return (
    <Sheet
      id={sheetId}
      className="nessa-detail-sheet"
      label="Agent working"
      onClose={onClose}
    >
      <SheetHandle />
      <SheetHeader>
        <SheetExpand />
        <SheetTitle>{workSummary({ work, running })}</SheetTitle>
        <SheetAction>Done</SheetAction>
      </SheetHeader>
      <SheetBody>
        <div ref={growing}>
          <React.Suspense fallback={<p>Loading the details…</p>}>
            <WorkSteps work={work} />
          </React.Suspense>
        </div>
      </SheetBody>
    </Sheet>
  )
}
