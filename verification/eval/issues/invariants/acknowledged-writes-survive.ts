import type { Invariant, RecordSnapshot } from "../../src/api.ts"
import { ACKNOWLEDGED, type Acknowledged } from "../records/acknowledged.ts"
import { ISSUE_CARDS } from "../records/issues.ts"
import { cards, withCards } from "./cards.ts"

function acknowledged(snapshot: RecordSnapshot): readonly Acknowledged[] {
  return (snapshot[ACKNOWLEDGED] ?? []).map((row) => row.value as Acknowledged)
}

export const acknowledgedWritesSurvive: Invariant = {
  name: "acknowledged-writes-survive",
  rule: "ISSUE-011",
  records: [ISSUE_CARDS, ACKNOWLEDGED],
  faults: ["restart"],
  control: {
    name: "an acknowledged issue is missing from the list",
    plant: (snapshot) => {
      const first = acknowledged(snapshot)[0]
      if (first === undefined) return snapshot
      return withCards(snapshot, (all) =>
        all.filter((card) => card.issueId !== first.issueId),
      )
    },
  },
  check(snapshot) {
    const listed = new Map(cards(snapshot).map((card) => [card.issueId, card]))
    for (const ack of acknowledged(snapshot)) {
      if (ack.reused.length > 0)
        return {
          holds: false,
          why: `#${ack.number} acknowledged version ${ack.reused[0]} again after version ${ack.version}`,
        }
      const card = listed.get(ack.issueId)
      if (card === undefined)
        return { holds: false, why: `#${ack.number} was acknowledged and is not listed` }
      if (card.number !== ack.number)
        return { holds: false, why: `#${ack.number} is listed as #${card.number}` }
      if (card.revision < ack.version)
        return {
          holds: false,
          why: `#${ack.number} is listed at version ${card.revision}, acknowledged at ${ack.version}`,
        }
      if (card.revision === ack.version && card.status !== ack.status)
        return {
          holds: false,
          why: `#${ack.number} is listed ${card.status}, acknowledged ${ack.status}`,
        }
      if (card.revision === ack.version && (card.parentId ?? null) !== ack.parentId)
        return {
          holds: false,
          why: `#${ack.number} is listed under ${card.parentId ?? "nothing"}, acknowledged under ${ack.parentId ?? "nothing"}`,
        }
    }
    return { holds: true }
  },
}
