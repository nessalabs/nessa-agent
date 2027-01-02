import { expect, it } from "vitest"
import {
  asTyped,
  bytesOf,
  changeOf,
  halvesOf,
  headingsOf,
  shownBody,
  withEndingsOf,
} from "./words"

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
  const ended = (body: string, typed: string) =>
    withEndingsOf(`---\r\n${body}`, body, typed)
  expect(ended(body, "one\nthree\n")).toBe("one\r\nthree\r\n")
  expect(ended("one", "one\ntwo")).toBe("one\r\ntwo")
  expect(ended("a\r\nb\nc\n", "a\nx\nc\n")).toBe("a\r\nx\r\nc\n")
  for (const body of texts(4)) expect(withEndingsOf(body, body, asTyped(body))).toBe(body)
  for (const body of ["a\r\nb\n", "a\n\n\r\n"])
    for (const typed of [...texts(3)].map(asTyped))
      expect(asTyped(withEndingsOf(body, body, typed))).toBe(typed)
  for (const body of ["a\nb\rc", "a\rb\n\nc", "\r\r\n\n"])
    for (const typed of ["a\nb\n\nc", "a\n\nc", "\n\n\n\n", ...texts(3)].map(asTyped))
      expect(asTyped(withEndingsOf(body, body, typed))).toBe(typed)
})

it("spec_defspage_005_a_text_is_shown_with_the_space_before_its_first_line", () => {
  expect(shownBody("\r\n  \n    code\nrest\n\n")).toBe("    code\nrest")
})

it("spec_defspage_005_headings_are_found_when_lines_end_with_two_characters", () => {
  const text = "One\r\n===\r\n\r\n```\r\n# no\r\n```\r\n## Two\r\n"
  const found = headingsOf(text)
  expect(found.map(({ text }) => text)).toEqual(["One", "Two"])
  expect(found.map(({ from }) => text.slice(from, from + 3))).toEqual(["One", "## "])
})

it("spec_defspage_006_the_header_is_split_off_by_bytes", () => {
  const header = "---\nname: é\n---\n"
  expect(halvesOf(`${header}語 text`, bytesOf(header))).toEqual({
    header,
    body: "語 text",
  })
})

it("spec_defspage_006_a_mark_at_the_start_of_a_file_is_kept", () => {
  const { header, body } = halvesOf("\uFEFF---\n---\ntext", 11)
  expect(header + body).toBe("\uFEFF---\n---\ntext")
})

it("spec_defspage_005_every_kind_of_heading_is_listed", () => {
  const text =
    "One\n===\n\n  ## Two ##\n\nThree\n---\n\n- no\n---\n\n```\n```js\n# no\n```\n#### Four\n"
  const found = headingsOf(text)
  expect(found.map((each) => each.text)).toEqual(["One", "Two", "Three", "Four"])
  for (const { from, line } of found)
    expect(text.slice(0, from).split("\n").length - 1).toBe(line)
})

it("spec_defspage_005_headings_leave_out_what_stands_in_code", () => {
  const found = headingsOf("# One\n\n```\n# no\n```\n~~~~\n~~~\n# no\n~~~~\n### `Two`\n")
  expect(found.map(({ text, isDeep }) => [text, isDeep])).toEqual([
    ["One", false],
    ["Two", true],
  ])
})
