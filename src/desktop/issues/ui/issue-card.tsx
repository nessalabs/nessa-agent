import type { IssueCard as Card } from "@nessa/client"
import { boardGateway } from "../model/board-key"
import { useNow } from "../../../clock"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { sessionTime } from "../../workspace/model/time-labels"
import { ThreadAvatar } from "./thread-avatar"

export type LeadState = "working" | "waiting" | "idle" | "unknown"

export function useLead(project: string, card: Card) {
  const threadId = card.lead?.threadId
  const gatewayId = boardGateway(project)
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

export function leadWaits(
  sessions: Readonly<Record<string, { readonly status: string } | undefined>>,
  gatewayId: string,
  card: Card,
): boolean {
  const threadId = card.lead?.threadId
  if (!threadId) return false
  const id = qualifyEntityId(gatewayId, threadId)
  return Object.hasOwn(sessions, id) && sessions[id]?.status === "needs-you"
}

export function useWaiting(project: string): (card: Card) => boolean {
  const gatewayId = boardGateway(project)
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  return (card) => leadWaits(sessions, gatewayId, card)
}

export function useAge(at: number): string {
  return sessionTime(at, useNow(60_000))
}

export function LeadName({ project, card }: { project: string; card: Card }) {
  const lead = useLead(project, card)
  if (!lead.threadId) return <span className="issue-who issue-who-none">No one</span>
  return (
    <span className="issue-who" data-lead={lead.state}>
      <ThreadAvatar
        sessionId={lead.threadId}
        name={lead.title ?? "Lead thread"}
        working={lead.state === "working"}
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
