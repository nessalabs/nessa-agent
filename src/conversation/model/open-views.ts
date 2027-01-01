import { neverAnswered, waitsForKey, type AgentView } from "./agent-view"
import { isOpen } from "./view-timer"

export function waitsForPerson(view: AgentView, nowMs: number): boolean {
  if (view.kind === "key") return waitsForKey(view)
  if (view.kind === "message") return view.state === "open" && neverAnswered(view)
  const { clock } = view
  if (!clock) return false
  if (clock.state === "finished") return isOpen(clock, nowMs)
  return clock.state === "running" || clock.state === "paused"
}

export function pillMark({ viewId, version, clock }: AgentView): string {
  return `${viewId} ${version}${clock?.state === "finished" ? ` rang ${clock.revision}` : ""}`
}

const MOST_HIDDEN = 200

export function withHidden(marks: readonly string[], mark: string): readonly string[] {
  return [...marks.filter((each) => each !== mark), mark].slice(-MOST_HIDDEN)
}

const RUNG = 0
const ENDS_BY_ITSELF = 1
const WAITS = 2

function urgency({ clock }: AgentView): [group: number, at: number] {
  if (clock?.state === "finished") return [RUNG, clock.endsAtMs ?? 0]
  if (clock?.state === "running") return [ENDS_BY_ITSELF, clock.endsAtMs ?? 0]
  return [WAITS, 0]
}

export function mostUrgentFirst(views: readonly AgentView[]): AgentView[] {
  return [...views].sort((a, b) => {
    const [groupA, atA] = urgency(a)
    const [groupB, atB] = urgency(b)
    return groupA - groupB || atA - atB
  })
}

const COMES_INTO_VIEW = 0.6
const LEAVES_VIEW = 0.2

export function isInView(was: boolean, shownPart: number): boolean {
  return was ? shownPart > LEAVES_VIEW : shownPart >= COMES_INTO_VIEW
}
