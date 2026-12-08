import type { Invariant } from "../../src/api.ts"
import { ISSUE_CARDS } from "../records/issues.ts"
import { cards, withCards } from "./cards.ts"

export const numbersUnique: Invariant = {
  name: "numbers-unique",
  rule: "ISSUE-011",
  records: [ISSUE_CARDS],
  faults: ["restart"],
  control: {
    name: "a second issue takes the first one's number",
    plant: (snapshot) =>
      withCards(snapshot, (all) =>
        all.length === 0
          ? all
          : [...all, { ...all[0], issueId: `${all[0].issueId}-planted` }],
      ),
  },
  check(snapshot) {
    const seen = new Map<number, string>()
    for (const card of cards(snapshot)) {
      const other = seen.get(card.number)
      if (other !== undefined && other !== card.issueId)
        return {
          holds: false,
          why: `#${card.number} is both ${other} and ${card.issueId}`,
        }
      seen.set(card.number, card.issueId)
    }
    const ids = new Set(cards(snapshot).map((card) => card.issueId))
    if (ids.size !== seen.size)
      return { holds: false, why: "one issue is listed under two numbers" }
    return { holds: true }
  },
}
