import { boardGateway } from "../../model/board-key"
import { createSelector } from "@reduxjs/toolkit"
import type { IssueCard } from "@nessa/client/internal"
import { parseQualifiedId, qualifyEntityId } from "../../../workspace/model/gateway-id"
import { boardCards } from "../../model/issue-copy"
import { isEveryProject } from "../../model/feed-key"
import type { IssuesCopy } from "./issues-slice"

export interface ThreadIssue {
  readonly project: string
  readonly issueId: string
  readonly number: number
  readonly title: string
  readonly status: IssueCard["status"]
  readonly role: "lead" | "helper"
}

type WithProjects = {
  issues: { copies: { projects: Readonly<Record<string, IssuesCopy>> } }
  workspace: { listedAs: Readonly<Record<string, string>> }
}

const none: readonly ThreadIssue[] = []

export type ThreadProjectOf = (gatewayId: string, projectId: string) => string

const sameProject: ThreadProjectOf = (gatewayId, projectId) =>
  qualifyEntityId(gatewayId, projectId)

const byThread = createSelector(
  [
    (state: WithProjects) => state.issues.copies.projects,
    (_state: WithProjects, projectOf: ThreadProjectOf) => projectOf,
  ],
  (projects, projectOf) => {
    const index = new Map<string, ThreadIssue[]>()
    const seen = new Set<string>()
    const add = (thread: string, issue: ThreadIssue) => {
      const listed = index.get(thread)
      if (listed) listed.push(issue)
      else index.set(thread, [issue])
    }
    const copies = Object.entries(projects).sort(
      ([a], [b]) => Number(isEveryProject(a)) - Number(isEveryProject(b)),
    )
    for (const [key, copy] of copies) {
      const gatewayId = boardGateway(key)
      const every = isEveryProject(key)
      for (const card of boardCards(copy)) {
        const qualified = qualifyEntityId(gatewayId, card.issueId)
        if (seen.has(qualified)) continue
        seen.add(qualified)
        const project = every ? projectOf(gatewayId, card.projectId) : key
        const at = (role: ThreadIssue["role"]): ThreadIssue => ({
          project,
          issueId: card.issueId,
          number: card.number,
          title: card.title,
          status: card.status,
          role,
        })
        if (card.lead) add(qualifyEntityId(gatewayId, card.lead.sessionId), at("lead"))
        for (const helper of card.helpers)
          add(qualifyEntityId(gatewayId, helper.sessionId), at("helper"))
      }
    }
    for (const listed of index.values()) listed.sort((a, b) => a.number - b.number)
    return index as ReadonlyMap<string, readonly ThreadIssue[]>
  },
)

export function selectIssuesOfThread(
  state: WithProjects,
  qualifiedSessionId: string,
  projectOf: ThreadProjectOf = sameProject,
): readonly ThreadIssue[] {
  const found = byThread(state, projectOf)
  const { rawId } = parseQualifiedId(qualifiedSessionId)
  const isMoved = Object.hasOwn(state.workspace.listedAs, rawId)
  return found.get(isMoved ? rawId : qualifiedSessionId) ?? none
}
