import type { IssueCard } from "@nessa/client/internal"
import type { Invariant } from "../../src/api.ts"
import { ISSUE_CARDS } from "../records/issues.ts"
import { cards, withCards } from "./cards.ts"

export const MAX_DEPTH = 8

function depthOf(card: IssueCard, byId: ReadonlyMap<string, IssueCard>): number | "loop" {
  const seen = new Set<string>()
  let depth = 1
  let at: IssueCard | undefined = card
  while (at?.parentId !== undefined) {
    if (seen.has(at.issueId)) return "loop"
    seen.add(at.issueId)
    at = byId.get(at.parentId)
    depth += 1
  }
  return depth
}

export const treeStaysATree: Invariant = {
  name: "tree-stays-a-tree",
  rule: "ISSUE-011",
  records: [ISSUE_CARDS],
  faults: ["restart"],
  control: {
    name: "an issue sits under itself",
    plant: (snapshot) =>
      withCards(snapshot, (all) =>
        all.map((card, index) =>
          index === 0 ? { ...card, parentId: card.issueId } : card,
        ),
      ),
  },
  check(snapshot) {
    const all = cards(snapshot)
    const byId = new Map(all.map((card) => [card.issueId, card]))
    for (const card of all) {
      const depth = depthOf(card, byId)
      if (depth === "loop")
        return { holds: false, why: `#${card.number} is under itself` }
      if (depth > MAX_DEPTH)
        return { holds: false, why: `#${card.number} sits ${depth} levels deep` }
      const parent = card.parentId === undefined ? undefined : byId.get(card.parentId)
      if (card.parentId !== undefined && parent === undefined)
        return { holds: false, why: `#${card.number}'s parent is not listed` }
      if (parent !== undefined && parent.projectId !== card.projectId)
        return {
          holds: false,
          why: `#${card.number} is under #${parent.number} in another project`,
        }
    }
    return { holds: true }
  },
}
