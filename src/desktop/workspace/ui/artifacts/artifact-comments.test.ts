import { describe, expect, it } from "vitest"
import { namesAgent } from "./artifact-comments"

describe("typing the agent's name in a comment", () => {
  it("[ARTIFACT-012] finds @ and the agent's name, whatever its case", () => {
    expect(namesAgent("@codex make it shorter", "Codex")).toBe(true)
    expect(namesAgent("please @Codex", "Codex")).toBe(true)
    expect(namesAgent("@ClaudeCode fix", "Claude Code")).toBe(true)
    expect(namesAgent("@GPT-5.1-Codex, shorten it", "GPT-5.1 Codex")).toBe(true)
  })

  it("[ARTIFACT-012] finds @agent for any agent", () => {
    expect(namesAgent("@agent tidy this", "Codex")).toBe(true)
  })

  it("[ARTIFACT-012] ignores another name, an email and a bare name", () => {
    expect(namesAgent("@sam look", "Codex")).toBe(false)
    expect(namesAgent("mail me@codex.dev", "Codex")).toBe(false)
    expect(namesAgent("codex make it shorter", "Codex")).toBe(false)
  })
})
