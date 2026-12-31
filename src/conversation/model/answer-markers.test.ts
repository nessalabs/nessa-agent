import { expect, it } from "vitest"
import { endsInWords, unmarked, withoutMarkers } from "./answer-markers"

const seen = '::browser-complete{title="Checked browser availability"}'

it("leaves out a line that only marks something for another app (PANELWORK-003)", () => {
  expect(withoutMarkers(seen, false)).toBe("")
  expect(withoutMarkers(`Fines vary.\n${seen}\n\nPay early.`, false)).toBe(
    "Fines vary.\n\nPay early.",
  )
  expect(
    withoutMarkers(`Done.\n::git-stage{cwd="/a b"} ::git-push{cwd='/r' x=true}`, false),
  ).toBe("Done.")
})

it("keeps what a person wrote or should read (PANELWORK-003)", () => {
  for (const text of [
    `Write ${seen} on its own line.`,
    `\`\`\`\n${seen}\n\`\`\``,
    '::code-comment{title="Race" body="Two writers" file="a.ts"}',
    "std::vec{}",
    "::before{}",
    "::browser-complete{title=",
    `1. Do\n\n    \`\`\`\n    ${seen}\n    \`\`\``,
    `- \`\`\`\n  ${seen}\n  \`\`\``,
    `Write:\n\n    ${seen}`,
    `\`\`\`\n\`\`\`js\n${seen}\n\`\`\``,
    "Costs 5::3",
  ])
    expect(withoutMarkers(text, false)).toBe(text)
})

it("never shows half a marker while it is being written (PANELWORK-003)", () => {
  for (let end = 2; end <= seen.length; end += 1)
    expect(withoutMarkers(`Hi.\n${seen.slice(0, end)}`, true)).toBe("Hi.")
  expect(withoutMarkers(`Hi.\n${seen}\nMore`, true)).toBe("Hi.\nMore")
})

it("reads a long line of unfinished markers at once (PANELWORK-003)", () => {
  for (const long of [
    '::a-b{c="d" '.repeat(20_000),
    `::a-b{${"a=b".repeat(20_000)}"`,
    `::a-b{x=${"a".repeat(50_000)}!"`,
    `${"> ".repeat(20_000)}::`,
  ]) {
    const started = performance.now()
    expect(withoutMarkers(long, false)).toBe(long)
    expect(performance.now() - started).toBeLessThan(500)
  }
})

it("keeps the words of a marker for the list of steps (PANELWORK-003)", () => {
  expect(unmarked(`${seen}\nFines vary.`, false)).toEqual({
    text: "Fines vary.",
    notes: ["Checked browser availability"],
  })
  expect(unmarked('::git-stage{cwd="/a"}', false).notes).toEqual([])
  expect(unmarked(seen.slice(0, -1), true).notes).toEqual([])
})

it("reads each value whole, and a line that ends as on Windows (PANELWORK-003)", () => {
  expect(unmarked('::a-b{title="Checked label = on"}\r\nHi.', false)).toEqual({
    text: "Hi.",
    notes: ["Checked label = on"],
  })
  expect(unmarked(`::git-stage{cwd="/a title='x'"}`, false).notes).toEqual([])
})

it("shows a finished comment while the answer goes on (PANELWORK-003)", () => {
  const comment = '::code-comment{title="Race" body="Two writers"}'
  expect(withoutMarkers(comment, true)).toBe(comment)
})

it("does not take a marker for words being written (PANELWORK-003)", () => {
  const text = (words: string) => ({ kind: "text", text: words })
  expect(endsInWords([text(seen.slice(0, 9)), text(seen.slice(9))])).toBe(false)
  expect(endsInWords([text("Hi."), { kind: "tool", text: "" }])).toBe(false)
  expect(endsInWords([{ kind: "tool", text: "" }, text("Hi.")])).toBe(true)
  expect(endsInWords(undefined)).toBe(false)
})
