import { describe, expect, it } from "vitest"

import { wordsAlone } from "./words-alone"

const typed = { executionId: "turn-1", userText: "hello", attachments: [], files: [] }

describe("which words can be sent again as they are", () => {
  it("[TURN-019|test|only-a-persons-own-words] says yes only to words a person typed with nothing beside them", () => {
    expect(wordsAlone(typed)).toBe(true)
    expect(wordsAlone({ ...typed, userText: "  " })).toBe(false)
    expect(wordsAlone({ ...typed, app: { server: "s", tool: "t" } })).toBe(false)
    expect(wordsAlone({ ...typed, agent: { name: "Codex" } })).toBe(false)
    expect(wordsAlone({ ...typed, plugin: "notes" })).toBe(false)
    expect(wordsAlone({ ...typed, attachments: [{}] })).toBe(false)
    expect(wordsAlone({ ...typed, files: [{}] })).toBe(false)
    expect(wordsAlone({ ...typed, uploads: [{}] })).toBe(false)
  })

  it("[TURN-019|test|a-nudge-is-not-sent-again] never offers Nessa's own reminder as the person's words", () => {
    const reminder =
      "[Unshown files] Your turn wrote or named `plan.md` but did not show them."
    expect(wordsAlone({ ...typed, userText: reminder })).toBe(true)
    expect(wordsAlone({ ...typed, executionId: "nudge-1", userText: reminder })).toBe(
      false,
    )
  })
})
