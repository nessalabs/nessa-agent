import { describe, expect, it } from "vitest"
import { reachableStates } from "../../../model/check-reachable"
import {
  noOrgEdit,
  orgEditReducer,
  shownRule,
  type OrgEdit,
  type OrgEditEvent,
  type OrgRuleRead,
} from "./org-edit"

const read = (revision: number, on: boolean): OrgRuleRead => ({
  revision,
  chosen: true,
  rule: { listed: on, sharingOut: on, sharingIn: on },
})

const seqs = [1, 2]

const alphabet: readonly OrgEditEvent[] = [
  { type: "toggle", read: read(4, true), key: "sharingOut" },
  { type: "toggle", read: read(9, false), key: "listed" },
  ...seqs.flatMap((seq) => [
    { type: "saved", seq, revision: 5 } as const,
    { type: "saveRefused", seq, refusal: "conflict" } as const,
    { type: "leaveAnswered", seq } as const,
    { type: "leaveRefused", seq, refusal: "unavailable" } as const,
  ]),
  { type: "rereadDone", rereads: 1 },
  { type: "rereadDone", rereads: 2 },
  { type: "leaveOpen" },
  { type: "leaveCancel" },
  { type: "leaveConfirm" },
]

function must(holds: boolean, why: string) {
  if (!holds) throw new Error(why)
}

const explored = reachableStates<OrgEdit, OrgEditEvent>({
  initial: noOrgEdit,
  actions: alphabet,
  step: orgEditReducer,
  maxDepth: 5,
})

function eachTransition(
  visit: (before: OrgEdit, event: OrgEditEvent, after: OrgEdit) => void,
) {
  for (const { state: before } of explored.states) {
    for (const event of alphabet) {
      visit(before, event, orgEditReducer(before, event))
    }
  }
}

const inFlight = (edit: OrgEdit) => [
  ...(edit.saving ? [edit.saving.seq] : []),
  ...(edit.leave.kind === "asking" ? [edit.leave.seq] : []),
]

describe("organization edits, every order up to five steps", () => {
  it("[ENTORG-015|property|stale-answer-dropped] never lets a result for another ask change anything", () => {
    eachTransition((before, event, after) => {
      if (event.type === "saved" || event.type === "saveRefused")
        must(before.saving?.seq === event.seq || after === before, "stale save answer")
      if (event.type === "leaveAnswered" || event.type === "leaveRefused") {
        const asking = before.leave.kind === "asking" ? before.leave.seq : undefined
        must(asking === event.seq || after === before, "stale leave answer")
      }
    })
  })

  it("[ENTORG-015|property|one-save-one-leave] keeps one save and one leave in flight, each under its own number", () => {
    eachTransition((before, event, after) => {
      const live = inFlight(after)
      must(new Set(live).size === live.length, "two asks share a number")
      must(after.seq >= before.seq, "numbers went back")
      must(
        live.every((seq) => seq <= after.seq),
        "a number not issued",
      )
      must(!(event.type === "toggle" && before.saving) || after === before, "second save")
    })
  })

  it("[ENTORG-015|property|leave-after-confirmation] asks to leave only from the confirmation and never twice", () => {
    eachTransition((before, event, after) => {
      if (event.type === "leaveConfirm") {
        must(
          before.leave.kind === "confirming"
            ? after.leave.kind === "asking"
            : after === before,
          "asked outside the confirmation",
        )
      }
      must(before.leave.kind !== "asked" || after.leave.kind === "asked", "asked again")
    })
  })

  it("[ENTORG-015|property|reread-after-save] reads the rule again after each answered save, and only then", () => {
    eachTransition((before, event, after) => {
      const answered =
        (event.type === "saved" || event.type === "saveRefused") &&
        before.saving?.seq === event.seq
      must(after.rereads === before.rereads + (answered ? 1 : 0), "reread count")
    })
  })

  it("[ENTORG-015|property|saved-rule-shown] shows the rule being saved, then the saved rule until a read at that revision or later", () => {
    const base = orgEditReducer(noOrgEdit, {
      type: "toggle",
      read: read(4, true),
      key: "sharingOut",
    })
    const submitted = { listed: true, sharingOut: false, sharingIn: true }
    expect(shownRule(read(4, true), base)).toEqual(submitted)
    const saved = orgEditReducer(base, { type: "saved", seq: 1, revision: 5 })
    expect(shownRule(read(4, true), saved)).toEqual(submitted)
    const landed = { ...read(5, false), rule: { ...submitted, sharingIn: false } }
    expect(shownRule(landed, saved)).toEqual(landed.rule)
    expect(shownRule(read(7, true), saved)).toEqual(read(7, true).rule)
  })

  it("[ENTORG-015|property|newest-refusal] shows the refusal of the last refused answer applied, and none after a new ask", () => {
    eachTransition((before, event, after) => {
      const kept = after.refusal === before.refusal
      if (event.type === "saveRefused" && before.saving?.seq === event.seq)
        must(after.refusal?.kind === "rule", "save refusal not shown")
      else if (
        event.type === "leaveRefused" &&
        before.leave.kind === "asking" &&
        before.leave.seq === event.seq
      )
        must(after.refusal?.kind === "leave", "leave refusal not shown")
      else if (
        after !== before &&
        (event.type === "toggle" || event.type === "leaveConfirm")
      )
        must(after.refusal === undefined, "refusal kept past a new ask")
      else must(kept, "refusal changed without an answer or an ask")
    })
  })

  it("[ENTORG-015|property|no-change-while-rereading] takes no change between an answered save and the read that follows it", () => {
    eachTransition((before, event, after) => {
      if (event.type === "toggle" && before.rereading)
        must(after === before, "toggle while rereading")
      if (event.type === "rereadDone")
        must(
          after.rereading === (before.rereading && event.rereads !== before.rereads),
          "reread settled by another number",
        )
    })
  })

  it("[ENTORG-015|property|next-change-on-saved] builds every change on what is shown, at the newest revision known", () => {
    const saving = orgEditReducer(noOrgEdit, {
      type: "toggle",
      read: read(4, true),
      key: "sharingOut",
    })
    const answered = orgEditReducer(saving, { type: "saved", seq: 1, revision: 5 })
    const saved = orgEditReducer(answered, { type: "rereadDone", rereads: 1 })
    const next = orgEditReducer(saved, {
      type: "toggle",
      read: read(4, true),
      key: "listed",
    })
    expect(next.saving).toEqual({
      seq: 2,
      revision: 5,
      rule: { listed: false, sharingOut: false, sharingIn: true },
    })
  })

  it("keeps the refusal of a save until the next save starts", () => {
    const saving = orgEditReducer(noOrgEdit, {
      type: "toggle",
      read: read(4, true),
      key: "listed",
    })
    const refused = orgEditReducer(saving, {
      type: "saveRefused",
      seq: 1,
      refusal: "not_allowed",
    })
    expect(refused.refusal).toEqual({ kind: "rule", refusal: "not_allowed" })
    const again = orgEditReducer(
      orgEditReducer(refused, { type: "rereadDone", rereads: 1 }),
      {
        type: "toggle",
        read: read(5, true),
        key: "listed",
      },
    )
    expect(again.refusal).toBeUndefined()
  })
})
