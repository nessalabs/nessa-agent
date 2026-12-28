import type { IssueCard } from "@nessa/client/internal"
import type { RecordRow, RecordSnapshot } from "../../src/api.ts"
import { ISSUE_CARDS } from "../records/issues.ts"

export function cards(snapshot: RecordSnapshot): readonly IssueCard[] {
  return (snapshot[ISSUE_CARDS] ?? []).map((row) => row.value as IssueCard)
}

export function withCards(
  snapshot: RecordSnapshot,
  change: (cards: IssueCard[]) => IssueCard[],
): RecordSnapshot {
  const changed = change(cards(snapshot).map((card) => ({ ...card })))
  const rows: RecordRow[] = changed.map((card) => ({
    record: ISSUE_CARDS,
    key: [card.number],
    value: card,
  }))
  return { ...snapshot, [ISSUE_CARDS]: rows }
}

export const CLOSED = new Set(["done", "canceled"])
