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
      if (first !== undefined)
        return withCards(snapshot, (all) =>
          all.filter((card) => card.issueId !== first.issueId),
        )
      const planted: Acknowledged = {
        issueId: "planted",
        number: 1,
        version: 1,
        status: "todo",
        parentId: null,
      }
      return {
        ...snapshot,
        [ACKNOWLEDGED]: [
          { record: ACKNOWLEDGED, key: [planted.issueId], value: planted },
        ],
      }
    },
  },
  check(snapshot) {
    const listed = new Map(cards(snapshot).map((card) => [card.issueId, card]))
    for (const ack of acknowledged(snapshot)) {
      const card = listed.get(ack.issueId)
      if (card === undefined)
        return { holds: false, why: `#${ack.number} was acknowledged and is not listed` }
      if (card.number !== ack.number)
        return { holds: false, why: `#${ack.number} is listed as #${card.number}` }
      if (card.version < ack.version)
        return {
          holds: false,
          why: `#${ack.number} is listed at version ${card.version}, acknowledged at ${ack.version}`,
        }
      if (card.version === ack.version && card.status !== ack.status)
        return {
          holds: false,
          why: `#${ack.number} is listed ${card.status}, acknowledged ${ack.status}`,
        }
      if (card.version === ack.version && (card.parentId ?? null) !== ack.parentId)
        return {
          holds: false,
          why: `#${ack.number} is listed under ${card.parentId ?? "nothing"}, acknowledged under ${ack.parentId ?? "nothing"}`,
        }
    }
    return { holds: true }
  },
}
