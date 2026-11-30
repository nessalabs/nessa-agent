/**
 * One issue's face on the board: its number and title, its labels, the lead
 * thread's avatar and name, whether that thread waits on the person (the
 * conversation's fact, read from the window's sessions), and how long ago it
 * last changed. No pills, no badges.
 */
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import type { IssueCard as Card } from "@nessa/client"
import { useNow } from "../../../clock"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { qualifyEntityId, parseQualifiedId } from "../../workspace/model/gateway-id"
import { sessionTime } from "../../workspace/model/time-labels"

/** What the lead thread is doing, from the window's own session index. */
export type LeadState = "working" | "waiting" | "idle" | "unknown"

export function useLead(project: string, card: Card) {
  const threadId = card.lead?.threadId
  const gatewayId = parseQualifiedId(project).gatewayId
  const qualified = threadId ? qualifyEntityId(gatewayId, threadId) : undefined
  const session = useWorkspaceSelector((state) =>
    qualified && Object.hasOwn(state.workspace.sessions, qualified)
      ? state.workspace.sessions[qualified]
      : undefined,
  )
  const state: LeadState = !qualified
    ? "idle"
    : !session
      ? "unknown"
      : session.status === "running"
        ? "working"
        : session.status === "needs-you"
          ? "waiting"
          : "idle"
  return { threadId: qualified, title: session?.title, state }
}

/** Which of a project's issues wait on the person, by their lead threads. */
export function useWaiting(project: string): (card: Card) => boolean {
  const gatewayId = parseQualifiedId(project).gatewayId
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  return (card) => {
    const threadId = card.lead?.threadId
    if (!threadId) return false
    const id = qualifyEntityId(gatewayId, threadId)
    return Object.hasOwn(sessions, id) && sessions[id]?.status === "needs-you"
  }
}

/** How long ago something changed, as the mock says it: "now", "4m", "3h", "Mon". */
export function useAge(at: number): string {
  return sessionTime(at, useNow(60_000))
}

/** The lead's avatar and thread name, or "No one". */
export function LeadName({ project, card }: { project: string; card: Card }) {
  const lead = useLead(project, card)
  if (!lead.threadId) return <span className="issue-who issue-who-none">No one</span>
  return (
    <span className="issue-who" data-lead={lead.state}>
      <RandomAvatar
        className="issue-avatar"
        seed={lead.threadId}
        name={lead.title ?? "Lead thread"}
        data-working={lead.state === "working" || undefined}
      />
      <span className="issue-who-name">{lead.title ?? "Lead thread"}</span>
    </span>
  )
}

export function IssueCardFace({
  project,
  card,
  pending,
}: {
  project: string
  card: Card
  /** The move waiting on the gateway, drawn before its answer. */
  pending?: boolean
}) {
  const lead = useLead(project, card)
  const age = useAge(card.updatedAt)
  return (
    <div className="issue-card-face" data-pending={pending || undefined}>
      <div className="issue-card-title">
        <span className="issue-number">{card.number}</span>
        <span className="issue-title">{card.title}</span>
      </div>
      <div className="issue-card-meta">
        <LeadName project={project} card={card} />
        {lead.state === "waiting" ? <span className="issue-decide">Decide</span> : null}
        <span className="issue-age">{age}</span>
      </div>
    </div>
  )
}
