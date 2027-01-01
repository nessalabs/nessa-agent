import { expect, it } from "vitest"
import { nameFrom, titleOf, withSkill, type Saved } from "./definition"
import { everything, listed, partOf } from "./listing"
import { lookOf, lookToKeep } from "./look"

const saved = (name: string, more: Partial<Saved> = {}): Saved => ({
  kind: "skill",
  name,
  description: "Use it.",
  inUse: 1,
  latest: 1,
  archived: false,
  changedAtMs: 0,
  turns: 0,
  ...more,
})
const names = (rows: readonly Saved[]) => rows.map(({ name }) => name)

it("spec_defspage_002_search_and_order_and_what_is_put_away", () => {
  const all = [
    saved("b", { changedAtMs: 1, turns: 5 }),
    saved("a", { changedAtMs: 2 }),
    saved("c", { archived: true }),
    saved("read-logs", { kind: "agent", description: "For CRASHES" }),
  ]
  expect(names(listed(all, everything))).toEqual(["a", "b", "read-logs"])
  expect(names(listed(all, { ...everything, sort: "used" }))[0]).toBe("b")
  expect(names(listed(all, { ...everything, sort: "name", show: "skill" }))).toEqual([
    "a",
    "b",
  ])
  expect(names(listed(all, { ...everything, putAway: true }))).toEqual(["c"])
  for (const words of ["read logs", "READ-LOGS", " crashes "])
    expect(names(listed(all, { ...everything, words }))).toEqual(["read-logs"])
})

it("spec_defspage_002_many_of_a_kind_are_folded_and_then_told_in_rows", () => {
  const rows = Array.from({ length: 13 }, (_, at) => saved(`s-${at}`))
  const first = partOf(rows, "skill", everything)
  expect([first?.items.length, first?.count, first?.looks]).toEqual([6, 13, "cards"])
  const whole = partOf(rows, "skill", { ...everything, show: "skill" })
  expect([whole?.items.length, whole?.looks]).toEqual([13, "rows"])
  expect(partOf(rows, "agent", everything)).toBeUndefined()
})

it("spec_defspage_003_a_typed_name_becomes_one_the_server_takes", () => {
  expect(nameFrom("  Résumé Writer! ", 64)).toBe("resume-writer")
  expect(nameFrom("語", 64)).toBe("")
  expect(nameFrom(`${"a".repeat(63)} b`, 64)).toBe("a".repeat(63))
  expect(titleOf("write-release_notes")).toBe("Write release notes")
})

it("spec_defspage_004_a_look_comes_from_the_name_until_one_is_chosen", () => {
  const ref = { kind: "skill", name: "write-release-notes" } as const
  expect(lookOf(ref)).toEqual(lookOf(ref))
  expect(lookOf(ref).icon).toBe("news")
  const chosen = { hue: "sky", shape: "cat", icon: "book" } as const
  expect(lookOf(ref, lookToKeep("skill", chosen))).toMatchObject({
    hue: "sky",
    icon: "book",
  })
  expect(lookOf(ref, { color: "constructor", picture: "cat" })).toEqual(lookOf(ref))
})

it("spec_defspage_008_giving_a_skill_twice_takes_it_away_again", () => {
  const with1 = withSkill({ model: "m", skills: [] }, "one")
  expect(with1).toEqual({ model: "m", skills: [{ name: "one" }] })
  expect(withSkill(with1, "one")).toEqual({ model: "m", skills: [] })
})
