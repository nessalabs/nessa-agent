import { describe, expect, it } from "vitest"
import type { ArtifactComment } from "../../model/artifacts"
import { namesAgent, threadsShown } from "./artifact-comments"
import { headingsOf } from "./artifact-document"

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

describe("which threads the rail lists", () => {
  const thread = (commentId: string, resolved: boolean) =>
    ({ commentId, resolved }) as unknown as ArtifactComment
  const comments = [thread("open", false), thread("done", true)]

  it("[ARTIFACT-019] leaves resolved threads out", () => {
    expect(threadsShown(comments, undefined).map((t) => t.commentId)).toEqual(["open"])
  })

  it("[ARTIFACT-019] lists a resolved thread the chat opened", () => {
    expect(threadsShown(comments, "done").map((t) => t.commentId)).toEqual([
      "open",
      "done",
    ])
  })
})

describe("outline headings", () => {
  it("strips inline markdown formatting so outline labels match rendered heading text", () => {
    const markdown = [
      "# **Overview** & `config`",
      "## See [the guide](https://example.com) for *details*",
      "### ~~Deprecated~~ _steps_ ###",
    ].join("\n")
    expect(headingsOf(markdown)).toEqual([
      { level: 1, text: "Overview & config" },
      { level: 2, text: "See the guide for details" },
      { level: 3, text: "Deprecated steps" },
    ])
  })
})
