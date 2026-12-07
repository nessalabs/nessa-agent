import { describe, expect, it } from "vitest"
import type { ComposerModel } from "../../model/composer-options"
import { leadChoices } from "./lead-choice"

const model = (provider: string, modelId: string) =>
  ({ provider, modelId, displayName: modelId }) as ComposerModel

describe("leadChoices", () => {
  it("offers each agent once, the default first, on the model a new chat starts on", () => {
    const models = [
      model("openai", "gpt-6"),
      model("anthropic", "claude-sonnet-5"),
      model("anthropic", "claude-opus-5"),
      model("opencode", "big-pickle"),
      model("openai", "gpt-6-mini"),
      model("elsewhere", "unrun"),
    ]
    expect(leadChoices(models)).toEqual([
      { agent: "claude", start: { agent: "claude", model: "claude-sonnet-5" } },
      { agent: "codex", start: { agent: "codex", model: "gpt-6" } },
      { agent: "opencode", start: { agent: "opencode", model: "big-pickle" } },
    ])
  })

  it("offers nothing when the catalogue runs no agent", () => {
    expect(leadChoices([model("elsewhere", "unrun")])).toEqual([])
    expect(leadChoices([])).toEqual([])
  })
})
