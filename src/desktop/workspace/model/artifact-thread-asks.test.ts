import { describe, expect, it } from "vitest"
import type { ArtifactAuthor, ArtifactComment } from "./artifacts"
import { threadAsksShown as shownWhen } from "./artifact-thread-asks"

const threadAsksShown = (
  messages: readonly Message[],
  artifactId: string,
  comments: readonly ArtifactComment[],
) => shownWhen(messages, artifactId, comments, true)
import type { Message } from "./transcript"

const person: ArtifactAuthor = { kind: "person", person: "p" }
const agentIn = (executionId: string): ArtifactAuthor => ({
  kind: "agent",
  person: "p",
  executionId,
})

const thread = (commentId: string, replyBy: ArtifactAuthor[] = []): ArtifactComment => ({
  commentId,
  version: 1,
  outdated: false,
  author: person,
  text: "Shorter, please",
  createdAt: 1,
  replies: replyBy.map((author, at) => ({
    replyId: `${commentId}-r${at}`,
    author,
    text: "Done",
    createdAt: 2,
  })),
  resolved: false,
})

const ask = (
  id: string,
  commentId: string,
  executions: string[],
  working: boolean,
  artifactId = "a1",
): Message => ({
  id,
  role: "user",
  at: 1,
  parts: [{ kind: "text", text: "Shorter, please" }],
  artifact: { artifactId, version: 1, commentId },
  threadAsk: { executions, working },
})

describe("what a comment thread shows of its asks", () => {
  it("shows working while an ask from the thread still runs", () => {
    const shown = threadAsksShown([ask("m1", "c1", ["e1"], true)], "a1", [thread("c1")])
    expect(shown.get("c1")).toBe("working")
  })

  it("keeps working while any ask runs, even when a newer one ended", () => {
    const shown = threadAsksShown(
      [ask("m1", "c1", ["e1"], true), ask("m2", "c1", ["e2"], false)],
      "a1",
      [thread("c1", [agentIn("e2")])],
    )
    expect(shown.get("c1")).toBe("working")
  })

  it("shows no reply when the newest ask ended without the agent answering it", () => {
    const shown = threadAsksShown(
      [ask("m1", "c1", ["e1"], false), ask("m2", "c1", ["e2"], false)],
      "a1",
      [thread("c1", [agentIn("e1")])],
    )
    expect(shown.get("c1")).toBe("no-reply")
  })

  it("shows nothing once the agent replied from any attempt of the ask", () => {
    const shown = threadAsksShown([ask("m1", "c1", ["e1", "e1b"], false)], "a1", [
      thread("c1", [agentIn("e1b")]),
    ])
    expect(shown.has("c1")).toBe(false)
  })

  it("does not count the person's own reply as the agent's", () => {
    const shown = threadAsksShown([ask("m1", "c1", ["e1"], false)], "a1", [
      thread("c1", [person]),
    ])
    expect(shown.get("c1")).toBe("no-reply")
  })

  it("ignores asks about another artifact and threads it does not list", () => {
    const shown = threadAsksShown(
      [ask("m1", "c1", ["e1"], true, "a2"), ask("m2", "gone", ["e2"], true)],
      "a1",
      [thread("c1")],
    )
    expect(shown.size).toBe(0)
  })

  it("holds back no reply until the comments read after the latest change answered", () => {
    const shown = shownWhen([ask("m1", "c1", ["e1"], false)], "a1", [thread("c1")], false)
    expect(shown.has("c1")).toBe(false)
    const working = shownWhen(
      [ask("m1", "c1", ["e1"], true)],
      "a1",
      [thread("c1")],
      false,
    )
    expect(working.get("c1")).toBe("working")
  })
})
