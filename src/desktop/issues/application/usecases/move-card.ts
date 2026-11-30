import { issueRefusal, type Issue } from "@nessa/client"
import { boardMove, type IssueStatusId } from "../../model/board"
import { canMove } from "../../model/issue-copy"
import type { IssuesCopy, IssuesEvents, IssuesGateway } from "../ports"

export interface MoveContext {
  readonly project: string
  readonly gateway: IssuesGateway
  readonly copy: () => IssuesCopy
  readonly events: IssuesEvents
  readonly newId: () => string
  readonly tracked: boolean
}

export type MoveMade =
  | { readonly made: "sent" }
  | { readonly made: "not-movable" }
  | { readonly made: "refused"; readonly reason: string }

export async function moveCard(
  context: MoveContext,
  move: { issueId: string; to: IssueStatusId; threadId?: string },
): Promise<MoveMade> {
  const { project, gateway, copy, events, newId } = context
  const before = copy()
  const card = Object.hasOwn(before.held, move.issueId)
    ? before.held[move.issueId]
    : undefined
  if (!card || !canMove(before, move.issueId)) return { made: "not-movable" }
  const decided = boardMove(
    { status: card.status, mirror: context.tracked && card.parentId === undefined },
    move.to,
  )
  if (typeof decided === "string") return { made: "refused", reason: decided }
  const threadId = move.threadId
  if (decided.kind === "pickThread" && threadId === undefined)
    return { made: "refused", reason: "Choose the thread that leads it." }
  const requestId = newId()
  events.moveSent({ project, issueId: move.issueId, requestId, to: move.to })
  const base = { issue: card.issueId, version: card.version }
  let answer: Promise<Issue>
  switch (decided.kind) {
    case "setStatus":
      answer = gateway.setStatus({ ...base, action: decided.action })
      break
    case "handOff":
      answer = gateway.handOff({ ...base, threadId: null })
      break
    case "pickThread":
      answer = gateway.handOff({ ...base, threadId: threadId ?? null })
      break
  }
  try {
    const issue = await answer
    events.moveSettled({ project, issueId: move.issueId, requestId, issue })
  } catch (error) {
    events.moveSettled({
      project,
      issueId: move.issueId,
      requestId,
      refused: issueRefusal(error) ?? null,
    })
  }
  return { made: "sent" }
}
