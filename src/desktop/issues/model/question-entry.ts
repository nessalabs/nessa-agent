import type { Decision, WaitingDecision } from "../../workspace"
import { stateOf } from "../../workspace/model/decisions"
import type { SentMessage } from "../../workspace/model/decisions-viewer"

export type QuestionRecord =
  | { readonly state: "none" }
  | {
      readonly state: "reading" | "read" | "failed"
      readonly decisions?: readonly Decision[]
    }

export type QuestionView =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "open"; readonly waiting: WaitingDecision }
  | {
      readonly kind: "decided"
      readonly answer: string
      readonly auto: boolean
      readonly atMs: number | undefined
    }
  | { readonly kind: "returned"; readonly reason: string }
  | { readonly kind: "replaced" }
  | { readonly kind: "withdrawn" }
  | { readonly kind: "screening" }
  | { readonly kind: "elsewhere" }
  | { readonly kind: "forgotten" }

export function questionView({
  askId,
  waiting,
  held,
  sent,
  record,
}: {
  readonly askId: string
  readonly waiting: WaitingDecision | undefined
  readonly held: boolean
  readonly sent: SentMessage | undefined
  readonly record: QuestionRecord
}): QuestionView {
  if (held)
    return sent?.returning
      ? { kind: "returned", reason: sent.text.trim() }
      : { kind: "decided", answer: sent?.text ?? "", auto: false, atMs: undefined }
  if (waiting) return { kind: "open", waiting }
  const decisions = record.state === "none" ? undefined : record.decisions
  const found = decisions?.find((each) => each.ask.askId === askId)
  if (found) {
    const outcome = found.outcome
    if (stateOf(found) === "screening") return { kind: "screening" }
    if (outcome.state === "waiting") return { kind: "elsewhere" }
    if (outcome.state === "returned") return { kind: "returned", reason: outcome.reason }
    if (outcome.state === "replaced") return { kind: "replaced" }
    if (outcome.state === "withdrawn") return { kind: "withdrawn" }
    const choice =
      outcome.choice === undefined ? undefined : found.ask.choices[outcome.choice]
    return {
      kind: "decided",
      answer: choice?.label ?? outcome.text,
      auto: outcome.settledBy === "auto_pick",
      atMs: outcome.atMs,
    }
  }
  if (record.state === "read") return { kind: "forgotten" }
  if (record.state === "reading") return { kind: "reading" }
  return { kind: "unread" }
}

export interface AskedQuestion {
  readonly entryId: string
  readonly askId: string
  readonly waiting: WaitingDecision | undefined
  readonly held: boolean
  readonly sent: SentMessage | undefined
  readonly record: QuestionRecord
}

export interface DecidedRow {
  readonly entryId: string
  readonly answer: string
  readonly auto: boolean
  readonly atMs: number | undefined
}

export function decidedRows(questions: readonly AskedQuestion[]): DecidedRow[] {
  return questions.flatMap((question) => {
    const view = questionView(question)
    if (view.kind !== "decided") return []
    return [
      {
        entryId: question.entryId,
        answer: view.answer,
        auto: view.auto,
        atMs: view.atMs,
      },
    ]
  })
}

export type ActivityItem<Entry> =
  | { readonly kind: "entry"; readonly entry: Entry }
  | { readonly kind: "decided"; readonly row: DecidedRow }

export function withDecidedRows<
  Entry extends { readonly entryId: string; readonly atMs: number },
>(entries: readonly Entry[], rows: readonly DecidedRow[]): ActivityItem<Entry>[] {
  const asked = new Map(entries.map((entry) => [entry.entryId, entry.atMs]))
  const placed = rows
    .filter((row) => asked.has(row.entryId))
    .map((row) => ({
      row,
      at: Math.max(row.atMs ?? Number.POSITIVE_INFINITY, asked.get(row.entryId) ?? 0),
    }))
    .sort((a, b) => a.at - b.at)
  const items: ActivityItem<Entry>[] = []
  let next = 0
  for (const entry of entries) {
    while (next < placed.length && (placed[next]?.at ?? 0) < entry.atMs) {
      const each = placed[next++]
      if (each) items.push({ kind: "decided", row: each.row })
    }
    items.push({ kind: "entry", entry })
  }
  for (; next < placed.length; next += 1) {
    const each = placed[next]
    if (each) items.push({ kind: "decided", row: each.row })
  }
  return items
}
