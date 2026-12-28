import { describe, expect, it } from "vitest"
import { refusalFrom } from "../../cloud/testing/part-contract"
import { everyRow } from "./every-row"

describe("reading every row", () => {
  it("[PAGEUI-008|test|whole-lists] joins the pages in order, and refuses a list that repeats itself", async () => {
    const pages: Readonly<Record<string, readonly [number[], string | undefined]>> = {
      start: [[1, 2], "a"],
      a: [[3], "b"],
      b: [[4], undefined],
    }
    const read = async (after = "start") => {
      const [rows, next] = pages[after] ?? [[], undefined]
      return { rows, next }
    }
    expect(await everyRow(read)).toEqual([1, 2, 3, 4])
    const looping = everyRow(async () => ({ rows: [1], next: "a" }))
    expect(await refusalFrom(looping)).toEqual({ kind: "malformed" })
  })
})
