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

it("spec_defspage_009_the_changed_lines_are_all_that_changed", () => {
  const all = [...words(4)].filter((each) => each.length > 0)
  for (const [at, before] of all.entries())
    for (const after of all.filter((_, other) => (at + other) % 7 === 0)) {
      const lines = changedLines(before.join("\n"), after.join("\n"))
      const count = (all: readonly string[], line: string) =>
        all.filter((each) => each === line).length
      const told = (sign: string, line: string) =>
        lines.filter((each) => each.sign === sign && each.line === line).length
      for (const line of ["a", "b", "c"])
        expect(count(before, line) - told("-", line) + told("+", line)).toBe(
          count(after, line),
        )
      if (before.join() === after.join()) expect(lines).toEqual([])
    }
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
