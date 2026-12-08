import { describe, expect, it } from "vitest"
import type { ComposerModel } from "../../model/composer-options"
import { choiceOrDefault, leadChoices, nobody } from "./lead-choice"

const model = (provider: string, modelId: string) =>
  ({ provider, modelId, displayName: modelId }) as ComposerModel

describe("leadChoices", () => {
  it("AGENTSEL-011: offers each agent once, the project's starting agent first, on the model a new chat starts on", () => {
    const models = [
      model("openai", "gpt-6"),
      model("anthropic", "claude-sonnet-5"),
      model("anthropic", "claude-opus-5"),
      model("opencode", "big-pickle"),
      model("openai", "gpt-6-mini"),
      model("elsewhere", "unrun"),
    ]
    expect(
      leadChoices(models, { provider: "openai", modelId: "gpt-6-mini" }, undefined),
    ).toEqual([
      { agent: "codex", start: { agent: "codex", model: "gpt-6-mini" } },
      { agent: "claude", start: { agent: "claude", model: "claude-sonnet-5" } },
      { agent: "opencode", start: { agent: "opencode", model: "big-pickle" } },
    ])
    expect(
      leadChoices(models, { provider: "anthropic", modelId: "claude-opus-5" }, undefined),
    ).toEqual([
      { agent: "claude", start: { agent: "claude", model: "claude-opus-5" } },
      { agent: "codex", start: { agent: "codex", model: "gpt-6" } },
      { agent: "opencode", start: { agent: "opencode", model: "big-pickle" } },
    ])
  })

  it("keeps the catalogue's order when the project's starting model is unknown or unlisted", () => {
    const models = [model("openai", "gpt-6"), model("anthropic", "claude-opus-5")]
    const inOrder = [
      { agent: "codex", start: { agent: "codex", model: "gpt-6" } },
      { agent: "claude", start: { agent: "claude", model: "claude-opus-5" } },
    ]
    expect(leadChoices(models, undefined, undefined)).toEqual(inOrder)
    expect(
      leadChoices(models, { provider: "openai", modelId: "gone" }, undefined),
    ).toEqual(inOrder)
  })

  it("follows the first choice until the person picks one that is still offered", () => {
    const choices = leadChoices(
      [model("openai", "gpt-6"), model("anthropic", "claude-opus-5")],
      { provider: "openai", modelId: "gpt-6" },
      undefined,
    )
    expect(choiceOrDefault(choices, null)).toBe("codex")
    expect(choiceOrDefault(choices, "claude")).toBe("claude")
    expect(choiceOrDefault(choices, "kiro")).toBe("codex")
    expect(choiceOrDefault([], null)).toBe(nobody)
    expect(choiceOrDefault(choices, nobody)).toBe(nobody)
  })

  it("AGENTSEL-011: offers only the agents the project's gateway runs, each on its own starting model, the project's agent first", () => {
    const models = [model("openai", "gpt-6"), model("opencode", "big-pickle")]
    const agents = [
      { agent: "claude", model: { provider: "anthropic", modelId: "claude-sonnet-5" } },
      { agent: "codex", model: { provider: "openai", modelId: "gpt-6" } },
    ]
    expect(
      leadChoices(models, { provider: "openai", modelId: "gpt-6-mini" }, agents),
    ).toEqual([
      { agent: "codex", start: { agent: "codex", model: "gpt-6-mini" } },
      { agent: "claude", start: { agent: "claude", model: "claude-sonnet-5" } },
    ])
    expect(
      leadChoices(models, { provider: "opencode", modelId: "big-pickle" }, agents),
    ).toEqual([
      { agent: "claude", start: { agent: "claude", model: "claude-sonnet-5" } },
      { agent: "codex", start: { agent: "codex", model: "gpt-6" } },
    ])
    expect(leadChoices(models, undefined, [])).toEqual([])
  })

  it("offers nothing when the catalogue runs no agent", () => {
    expect(leadChoices([model("elsewhere", "unrun")], undefined, undefined)).toEqual([])
    expect(leadChoices([], undefined, undefined)).toEqual([])
  })
})
