import { describe, expect, it } from "vitest"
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
  { type: "leaveOpen" },
  { type: "leaveCancel" },
  { type: "leaveConfirm" },
]

function must(holds: boolean, why: string) {
  if (!holds) throw new Error(why)
}

function walk(
  depth: number,
  visit: (before: OrgEdit, event: OrgEditEvent, after: OrgEdit) => void,
) {
  const go = (edit: OrgEdit, left: number) => {
    if (left === 0) return
    for (const event of alphabet) {
      const next = orgEditReducer(edit, event)
      visit(edit, event, next)
      go(next, left - 1)
    }
  }
  go(noOrgEdit, depth)
}

const inFlight = (edit: OrgEdit) => [
  ...(edit.saving ? [edit.saving.seq] : []),
  ...(edit.leave.kind === "asking" ? [edit.leave.seq] : []),
]

describe("organization edits, every order up to five steps", () => {
  it("[ENTORG-015|property|stale-answer-dropped] never lets a result for another ask change anything", () => {
    walk(5, (before, event, after) => {
      if (event.type === "saved" || event.type === "saveRefused")
        must(before.saving?.seq === event.seq || after === before, "stale save answer")
      if (event.type === "leaveAnswered" || event.type === "leaveRefused") {
        const asking = before.leave.kind === "asking" ? before.leave.seq : undefined
        must(asking === event.seq || after === before, "stale leave answer")
      }
    })
  })

  it("[ENTORG-015|property|one-save-one-leave] keeps one save and one leave in flight, each under its own number", () => {
    walk(5, (before, event, after) => {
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
    walk(5, (before, event, after) => {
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
    walk(5, (before, event, after) => {
      const answered =
        (event.type === "saved" || event.type === "saveRefused") &&
        before.saving?.seq === event.seq
      must(after.rereads === before.rereads + (answered ? 1 : 0), "reread count")
    })
  })

  it("[ENTORG-015|property|saved-rule-shown] shows the rule being saved, then the saved rule until a read catches up", () => {
    walk(4, (_, __, after) => {
      const old = read(1, false)
      const shown = shownRule(old, after)
      const expected = after.saving
        ? after.saving.rule
        : after.settled && old.revision < after.settled.revision
          ? after.settled.rule
          : old.rule
      expect(shown).toEqual(expected)
      expect(shownRule({ ...old, revision: 99 }, after)).toEqual(
        after.saving ? after.saving.rule : old.rule,
      )
    })
    const saving = orgEditReducer(noOrgEdit, {
      type: "toggle",
      read: read(4, true),
      key: "sharingOut",
    })
    expect(saving.saving).toEqual({
      seq: 1,
      revision: 4,
      rule: { listed: true, sharingOut: false, sharingIn: true },
    })
  })

  it("[ENTORG-015|property|next-change-on-saved] builds every change on what is shown, at the newest revision known", () => {
    const saving = orgEditReducer(noOrgEdit, {
      type: "toggle",
      read: read(4, true),
      key: "sharingOut",
    })
    const saved = orgEditReducer(saving, { type: "saved", seq: 1, revision: 5 })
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
      refusal: "forbidden",
    })
    expect(refused.ruleRefusal).toBe("forbidden")
    const again = orgEditReducer(refused, {
      type: "toggle",
      read: read(5, true),
      key: "listed",
    })
    expect(again.ruleRefusal).toBeUndefined()
  })
})
