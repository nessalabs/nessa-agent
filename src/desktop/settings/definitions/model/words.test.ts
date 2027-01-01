import { expect, it } from "vitest"
import { asTyped, bytesOf, changeOf, halvesOf, headingsOf, withEndingsOf } from "./words"

const pieces = ["a", "b", "\n", "é", "語", "😀", "😁", "\r\n"]

function* texts(longest: number): Generator<string> {
  let some = [""]
  for (let length = 0; length <= longest; length += 1) {
    yield* some
    some = some.flatMap((text) => pieces.map((piece) => text + piece))
  }
}

function applied(before: string, change: ReturnType<typeof changeOf>): string {
  if (change.text === undefined) return before
  const bytes = new TextEncoder().encode(before)
  const strict = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })
  const kept = (from: number, to: number) => strict.decode(bytes.subarray(from, to))
  return (
    kept(0, change.keepStart ?? 0) +
    change.text +
    kept(bytes.length - (change.keepEnd ?? 0), bytes.length)
  )
}

it("spec_defspage_006_a_change_puts_the_new_text_together_from_whole_characters", () => {
  const all = [...texts(3)]
  for (const before of all.filter((_, at) => at % 3 === 0))
    for (const after of all.filter((_, at) => at % 5 === 0)) {
      const change = changeOf("SKILL.md", before, after)
      expect(applied(before, change)).toBe(after)
      const kept = (change.keepStart ?? 0) + (change.keepEnd ?? 0)
      expect(kept).toBeLessThanOrEqual(Math.min(bytesOf(before), bytesOf(after)))
    }
})

it("spec_defspage_006_line_endings_of_a_file_are_kept", () => {
  const body = "one\r\ntwo\r\n"
  expect(asTyped(body)).toBe("one\ntwo\n")
  expect(withEndingsOf(body, "one\nthree\n")).toBe("one\r\nthree\r\n")
  expect(withEndingsOf("one\r\ntwo\n", "one\n")).toBe("one\n")
})

it("spec_defspage_006_the_header_is_split_off_by_bytes", () => {
  const header = "---\nname: é\n---\n"
  expect(halvesOf(`${header}語 text`, bytesOf(header))).toEqual({
    header,
    body: "語 text",
  })
})

it("spec_defspage_005_headings_leave_out_what_stands_in_code", () => {
  const found = headingsOf("# One\n\n```\n# no\n```\n~~~~\n~~~\n# no\n~~~~\n### `Two`\n")
  expect(found.map(({ text, isDeep }) => [text, isDeep])).toEqual([
    ["One", false],
    ["Two", true],
  ])
})
