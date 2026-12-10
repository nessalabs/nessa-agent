import { describe, expect, it } from "vitest"
import { consistentIndex, contradicts, defaultModel, nowLine } from "./workspace-index"
import { defaultComposerModel } from "../../model/composer-options"
import { listedModels } from "../../../test/listed-models"

describe("the model a new session starts on", () => {
  it("is the composer's own default among the listed models, not a second copy of it", () => {
    const composer = defaultComposerModel(listedModels())
    expect(defaultModel(listedModels())).toEqual({
      provider: composer?.provider,
      modelId: composer?.modelId,
    })
  })

  it("is nothing when the gateway lists no model: no session can start", () => {
    expect(defaultModel([])).toBeUndefined()
  })
})

describe("the index the workspace takes", () => {
  const section = (id: string) => ({ id, name: id })
  const channel = (id: string, sectionId: string) => ({
    id,
    name: id,
    sectionId,
    private: false,
    topic: "",
  })
  const session = (id: string, channelId: string) => ({
    id,
    channelId,
    title: id,
    agent: "claude" as const,
    model: { provider: "anthropic", modelId: "claude-opus-5" },
    status: "idle" as const,
    startedAt: 1,
    updatedAt: 1,
    preview: "",
    pinned: false,
    unread: false,
    revision: 1,
  })

  it("takes an index that contradicts nothing as it is", () => {
    const index = {
      sections: [section("s")],
      channels: [channel("c", "s")],
      sessions: [session("a", "c")],
    }
    const taken = consistentIndex(index)
    expect(taken.index).toEqual(index)
    expect(contradicts(taken.contradictions)).toBe(false)
  })

  it("leaves out a channel under no section it lists, and the sessions in it", () => {
    const taken = consistentIndex({
      sections: [section("s")],
      channels: [channel("c", "s"), channel("orphan", "gone")],
      sessions: [session("a", "c"), session("stranded", "orphan")],
    })
    expect(taken.index.channels.map((c) => c.id)).toEqual(["c"])
    expect(taken.index.sessions.map((c) => c.id)).toEqual(["a"])
    expect(taken.contradictions).toEqual({
      sections: [],
      channels: ["orphan"],
      sessions: ["stranded"],
    })
  })

  it("keeps the first of an id listed twice, section, channel or session", () => {
    const taken = consistentIndex({
      sections: [section("s"), { id: "s", name: "again" }],
      channels: [channel("c", "s"), { ...channel("c", "s"), name: "again" }],
      sessions: [session("a", "c"), { ...session("a", "c"), title: "again" }],
    })
    expect(taken.index.sections).toEqual([section("s")])
    expect(taken.index.channels).toEqual([channel("c", "s")])
    expect(taken.index.sessions.map((s) => s.title)).toEqual(["a"])
    expect(taken.contradictions).toEqual({
      sections: ["s"],
      channels: ["c"],
      sessions: ["a"],
    })
  })
})

describe("the source's line of what is going on", () => {
  const summaryWith = (now: string | undefined) => ({
    id: "s",
    channelId: "c",
    title: "S",
    model: { provider: "anthropic", modelId: "claude-opus-5" },
    status: "running" as const,
    startedAt: 1,
    updatedAt: 2,
    preview: "",
    now,
    pinned: false,
    unread: false,
    revision: 1,
  })

  it("is the line as the source sent it, when it says something", () => {
    expect(nowLine(summaryWith("  Running the tests\n"))).toBe("  Running the tests\n")
  })

  it("is nothing when absent, empty, or only whitespace", () => {
    for (const blank of [undefined, "", " ", "\n", "\t \u00a0"])
      expect(nowLine(summaryWith(blank))).toBeNull()
  })
})
