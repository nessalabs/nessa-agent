import type { DefinitionNumbers } from "./compare"
import { expect, it } from "vitest"
import {
  changedFiles,
  changedLines,
  duration,
  failsComparedWith,
  percent,
  thousands,
} from "./compare"

const numbers = (turns: number, failed: number) =>
  ({ version: 1, turns, failed }) as DefinitionNumbers

it("spec_defspage_009_versions_are_compared_only_when_it_is_unlikely_to_be_luck", () => {
  expect(failsComparedWith(numbers(29, 0), numbers(200, 100))).toBe("too_few")
  expect(failsComparedWith(undefined, numbers(200, 100))).toBe("too_few")
  expect(failsComparedWith(numbers(100, 3), numbers(100, 20))).toBe("better")
  expect(failsComparedWith(numbers(100, 20), numbers(100, 3))).toBe("worse")
  expect(failsComparedWith(numbers(100, 4), numbers(100, 6))).toBe("same")
  expect(failsComparedWith(numbers(100, 0), numbers(100, 0))).toBe("same")
})

function* words(longest: number): Generator<readonly string[]> {
  let some: readonly (readonly string[])[] = [[]]
  for (let length = 0; length <= longest; length += 1) {
    yield* some
    some = some.flatMap((each) => ["a", "b", "c"].map((next) => [...each, next]))
  }
}

function longestShared(a: readonly string[], b: readonly string[]): number {
  const table = Array.from({ length: a.length + 1 }, () => Array(b.length + 1).fill(0))
  for (let i = a.length - 1; i >= 0; i -= 1)
    for (let j = b.length - 1; j >= 0; j -= 1)
      table[i][j] =
        a[i] === b[j]
          ? table[i + 1][j + 1] + 1
          : Math.max(table[i + 1][j], table[i][j + 1])
  return table[0][0]
}

const isWithin = (part: readonly string[], whole: readonly string[]) => {
  let at = 0
  for (const line of whole) if (line === part[at]) at += 1
  return at === part.length
}

it("spec_defspage_009_the_changed_lines_are_the_fewest_that_make_one_the_other", () => {
  const all = [...words(4)].filter((each) => each.length > 0)
  for (const [at, before] of all.entries())
    for (const after of all.filter((_, other) => (at + other) % 7 === 0)) {
      const lines = changedLines(before.join("\n"), after.join("\n"))
      const told = (sign: string) =>
        lines.filter((each) => each.sign === sign).map(({ line }) => line)
      const shared = longestShared(before, after)
      expect(told("-")).toHaveLength(before.length - shared)
      expect(told("+")).toHaveLength(after.length - shared)
      expect(isWithin(told("-"), before)).toBe(true)
      expect(isWithin(told("+"), after)).toBe(true)
    }
})

it("spec_defspage_009_a_changed_start_and_end_of_a_long_text_are_four_lines", () => {
  const text = (first: string, last: string) =>
    [first, ...Array.from({ length: 5_000 }, (_, at) => `line ${at}`), last].join("\n")
  expect(changedLines(text("a", "b"), text("c", "d"))).toEqual([
    { sign: "-", line: "a" },
    { sign: "+", line: "c" },
    { sign: "-", line: "b" },
    { sign: "+", line: "d" },
  ])
  expect(changedLines("a\n\nb", "a\nb")).toEqual([{ sign: "-", line: "" }])
  const other = (word: string) =>
    Array.from({ length: 1_500 }, (_, at) => `${word} ${at}`).join("\n")
  expect(changedLines(other("a"), other("b"))).toHaveLength(3_000)
})

it("spec_defspage_009_files_that_came_went_or_changed_are_named", () => {
  const file = (path: string, digest: string) => ({ path, digest, bytes: 1 })
  expect(
    changedFiles(
      [file("a", "1"), file("b", "1"), file("c", "1")],
      [file("a", "1"), file("b", "2"), file("d", "1")],
    ),
  ).toEqual(["b", "d", "c"])
})

it("spec_defspage_009_numbers_are_told_short", () => {
  expect([duration(59_000), duration(60_000), duration(605_000)]).toEqual([
    "59s",
    "1m 00s",
    "10m 05s",
  ])
  expect([percent(0), percent(0.004), percent(0.126)]).toEqual(["0%", "under 1%", "13%"])
  expect([thousands(999), thousands(1200), thousands(28_400)]).toEqual([
    "999",
    "1.2k",
    "28k",
  ])
})
