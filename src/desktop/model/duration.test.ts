import { expect, it } from "vitest"
import { durationWords } from "./duration"

it.each([
  [-5, "0s"],
  [400, "0.4s"],
  [6_000, "6s"],
  [9_960, "10s"],
  [42_000, "42s"],
  [59_600, "1m"],
  [88_000, "1m 28s"],
  [119_700, "2m"],
  [3_600_000, "1h"],
  [19_440_000, "5h 24m"],
])("says %i ms as %s", (ms, words) => expect(durationWords(ms)).toBe(words))
