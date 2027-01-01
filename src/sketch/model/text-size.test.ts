import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import { readWritten } from "./written"
import { changedTextSize, nextTextSize, TEXT_SIZES, textStepOf } from "./text-size"

const sizes = TEXT_SIZES.map(({ size }) => size)

it("[ONSCREEN-047|test|every-step] each press is one size up, and the largest starts over", () => {
  const seen = [14]
  while (seen.length <= sizes.length) seen.push(nextTextSize(seen.at(-1) ?? 0).size)
  expect(seen).toEqual([14, 16, 19, 23, 28, 13, 14])
})

it("[ONSCREEN-048|test|asked-change] larger and smaller stop at the ends, and a size takes the nearest", () => {
  expect(changedTextSize(14, "larger").size).toBe(16)
  expect(changedTextSize(28, "larger").size).toBe(28)
  expect(changedTextSize(13, "smaller").size).toBe(13)
  expect(changedTextSize(14, 22).size).toBe(23)
  for (const [step, size] of sizes.entries()) expect(textStepOf(size)).toBe(step)
  expect([0, 200].map((size) => changedTextSize(size, "larger").size)).toEqual([14, 28])
})

it("[ONSCREEN-048|test|asked-line] a change is read from one line, and nothing else is a size", () => {
  const textSize = (line: string) => readWritten(line, true).textSize
  expect(textSize("text larger")).toBe("larger")
  expect(textSize("text smaller")).toBe("smaller")
  expect(textSize("text 19")).toBe(19)
  expect(readWritten("text 1", false).skipped).toEqual([])
  for (const line of ["text", "text 12", "text 29", "text big", "text 1e1"])
    expect(readWritten(line, true)).toMatchObject({ skipped: [line] })
  expect(readWritten("text larger\ntext 23", true)).toMatchObject({
    textSize: "larger",
    skipped: ["text 23"],
  })
})

it("[ONSCREEN-048|test|told-sizes] the agent is told the sizes that count", () => {
  const told = readFileSync(
    "crates/nessa-conversation/src/application/service/tools/tool_names.rs",
    "utf8",
  )
  expect(told).toContain(`a size from ${sizes.at(0)} to ${sizes.at(-1)}`)
})
