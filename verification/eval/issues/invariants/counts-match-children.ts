import type { Invariant } from "../../src/api.ts"
import { ISSUE_CARDS } from "../records/issues.ts"
import { cards, withCards } from "./cards.ts"

export const countsMatchChildren: Invariant = {
  name: "counts-match-children",
  rule: "ISSUE-011",
  records: [ISSUE_CARDS],
  faults: ["restart"],
  control: {
    name: "a parent counts one child too many",
    plant: (snapshot) =>
      withCards(snapshot, (all) =>
        all.map((card, index) =>
          index === 0 ? { ...card, childCount: card.childCount + 1 } : card,
        ),
      ),
  },
  check(snapshot) {
    const all = cards(snapshot)
    for (const card of all) {
      const children = all.filter((each) => each.parentId === card.issueId)
      const done = children.filter((each) => each.status === "done").length
      if (card.childCount !== children.length || card.doneChildren !== done)
        return {
          holds: false,
          why: `#${card.number} shows ${card.doneChildren}/${card.childCount} but has ${done}/${children.length}`,
        }
    }
    return { holds: true }
  },
}
