/**
 * One issue's face on the board and in the list: its number and title, the
 * lead thread's avatar and whether it is working or waiting on the person
 * (the conversation's fact, read from the window's sessions), helpers,
 * sub-issues and the GitHub reference as plain text. No pills, no badges.
 */
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import type { IssueCard as Card } from "@nessa/client"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { qualifyEntityId, parseQualifiedId } from "../../workspace/model/gateway-id"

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

const leadWords: Record<LeadState, string> = {
  working: "working",
  waiting: "waiting on you",
  idle: "",
  unknown: "",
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
  const reference = card.external.find((link) => link.source === "github")?.reference
  return (
    <div className="issue-card-face" data-pending={pending || undefined}>
      <div className="issue-card-title">
        <span className="issue-number">#{card.number}</span>
        <span className="issue-title">{card.title}</span>
      </div>
      <div className="issue-card-meta">
        {lead.threadId ? (
          <span className="issue-lead" data-lead={lead.state}>
            <RandomAvatar
              className="issue-avatar"
              seed={lead.threadId}
              name={lead.title ?? "Lead thread"}
              data-working={lead.state === "working" || undefined}
            />
            <span className="issue-lead-name">{lead.title ?? "Lead thread"}</span>
            {leadWords[lead.state] ? (
              <span className="issue-lead-state">{leadWords[lead.state]}</span>
            ) : null}
          </span>
        ) : (
          <span className="issue-lead issue-lead-none">No one</span>
        )}
        <span className="issue-card-counts">
          {card.helperCount > 0 ? <span>+{card.helperCount} helping</span> : null}
          {card.childCount > 0 ? (
            <span>
              {card.childCount} {card.childCount === 1 ? "sub-issue" : "sub-issues"}
            </span>
          ) : null}
          {card.entryCount > 1 ? (
            <span>
              {card.entryCount - 1} {card.entryCount === 2 ? "update" : "updates"}
            </span>
          ) : null}
          {reference ? <span className="issue-reference">{reference}</span> : null}
        </span>
      </div>
    </div>
  )
}
