import type { IssueCard } from "@nessa/client/internal"
import type { RecordSourceFactory } from "../../src/api.ts"
import { everyIssue, ownerConnection } from "../client.ts"

export const ISSUE_CARDS = "issues.cards"

export const issueRecords: RecordSourceFactory = (gateway) => ({
  records: [ISSUE_CARDS],
  async rows(record, scope) {
    if (record !== ISSUE_CARDS) return []
    const cards: readonly IssueCard[] = await ownerConnection(
      gateway,
      "records",
      (client) => everyIssue(client, scope),
    )
    return cards.map((card) => ({ record, key: [card.number], value: card }))
  },
})
