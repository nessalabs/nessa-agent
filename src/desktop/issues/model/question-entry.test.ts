import { describe, expect, it } from "vitest"
import type { Decision } from "../../workspace/model/decisions"
import type { OwnerAsk } from "../../workspace/model/workspace-index"
import {
  decidedRows,
  questionView,
  withDecidedRows,
  type AskedQuestion,
} from "./question-entry"

const ask = (askId: string): OwnerAsk => ({
  askId,
  question: `Question ${askId}`,
  choices: [
    { label: "Ship", consequence: "It ships." },
    { label: "Hold", consequence: "It waits." },
  ],
  recommended: 0,
  reason: "Why",
})

const decided = (askId: string, atMs: number, auto = false): Decision => ({
  ask: ask(askId),
  askedAtMs: 0,
  outcome: {
    state: "decided",
    text: "Hold",
    choice: 1,
    atMs,
    settledBy: auto ? ("auto_pick" as const) : ("pill" as const),
  },
})

const question = (
  entryId: string,
  askId: string,
  decisions: readonly Decision[],
  extra: Partial<AskedQuestion> = {},
): AskedQuestion => ({
  entryId,
  askId,
  waiting: undefined,
  held: false,
  sent: undefined,
  record: { state: "read", decisions },
  ...extra,
})

const entry = (entryId: string, at: number) => ({ entryId, atMs: at })

describe("the decided rows on an issue's Activity", () => {
  it("comes from what the entry shows, never from the issue", () => {
    const record = [
      decided("a1", 30),
      decided("a2", 40, true),
      { ask: ask("a3"), askedAtMs: 0, outcome: { state: "waiting" as const } },
      { ask: ask("a4"), askedAtMs: 0, outcome: { state: "replaced" as const, atMs: 5 } },
    ]
    expect(
      decidedRows([
        question("e1", "a1", record),
        question("e2", "a2", record),
        question("e3", "a3", record),
        question("e4", "a4", record),
        question("e5", "a5", record),
      ]),
    ).toEqual([
      { entryId: "e1", answer: "Hold", auto: false, atMs: 30 },
      { entryId: "e2", answer: "Hold", auto: true, atMs: 40 },
    ])
  })

  it("shows an answer held here as decided now", () => {
    expect(
      decidedRows([
        question("e1", "a1", [], { held: true, sent: { id: "m1", text: "Ship" } }),
      ]),
    ).toEqual([{ entryId: "e1", answer: "Ship", auto: false, atMs: undefined }])
  })

  it("places each row at its answer's time, never before its question", () => {
    const items = withDecidedRows(
      [entry("q", 10), entry("u", 20), entry("v", 50)],
      [
        { entryId: "q", answer: "Ship", auto: false, atMs: 30 },
        { entryId: "u", answer: "Hold", auto: false, atMs: 5 },
        { entryId: "gone", answer: "Hold", auto: false, atMs: 1 },
      ],
    )
    expect(
      items.map((item) =>
        item.kind === "entry" ? item.entry.entryId : `d:${item.row.entryId}`,
      ),
    ).toEqual(["q", "u", "d:u", "d:q", "v"])
  })

  it("puts an answer with no time yet last", () => {
    const items = withDecidedRows(
      [entry("q", 10), entry("v", 50)],
      [{ entryId: "q", answer: "Ship", auto: false, atMs: undefined }],
    )
    expect(items.map((item) => item.kind)).toEqual(["entry", "entry", "decided"])
  })
})

it("shows an ask the person sent back as sent back, not decided, while it is still listed", () => {
  const sent = { id: "m1", text: " the freeze is on ", returning: true as const }
  expect(questionView(question("e1", "a1", [], { held: true, sent }))).toEqual({
    kind: "returned",
    reason: "the freeze is on",
  })
  expect(decidedRows([question("e1", "a1", [], { held: true, sent })])).toEqual([])
})

it("[DHLP-002|test|issue-question-screening] says a question the helper is reading is screening, not waiting on the person", () => {
  const reading = { ...ask("a1"), screeningDeadlineMs: 50 }
  const view = (shown: OwnerAsk) =>
    questionView({
      askId: "a1",
      waiting: undefined,
      held: false,
      sent: undefined,
      record: {
        state: "read",
        decisions: [{ ask: shown, askedAtMs: 0, outcome: { state: "waiting" } }],
      },
    })
  expect(view(reading)).toEqual({ kind: "screening" })
  expect(view({ ...reading, shownAtMs: 20 })).toEqual({ kind: "elsewhere" })
})
