import { describe, expect, it } from "vitest"
import { modelPickerNote } from "./composer-model"

const pick = {
  messageId: "m",
  model: { provider: "openai", modelId: "astra" },
  selection: { agent: "codex", modelId: "astra" },
  attempt: { requestId: "r", method: "switchAgent" },
  reason: "unavailable",
} as const

describe("model picker notes", () => {
  it.each([
    [
      "agent_sign_in_required",
      "Codex isn’t signed in where this chat runs. Sign it in there, then choose it again.",
    ],
    ["model_unavailable", "This model isn’t available. Choose another model."],
    [
      "approval_mode_unavailable",
      "This model doesn’t support the chat’s access. Choose another model.",
    ],
    ["agent_unsupported", "This agent isn’t available here. Choose another model."],
    ["agent_unavailable", "This agent isn’t available here. Choose another model."],
    ["model_change_not_applied", "Model didn’t change. Choose again to try."],
    ["conversation_configuration_changed", "This chat can’t be reopened."],
    ["invalid_request", "The model change wasn’t made. Choose again to try."],
  ])("explains %s", (code, text) => {
    expect(
      modelPickerNote({ ...pick, state: "refused", code }, undefined, false, []),
    ).toEqual({ tone: "warning", text })
  })

  it("distinguishes a superseded selection, a lost answer and a busy turn", () => {
    expect(
      modelPickerNote({ ...pick, state: "superseded" }, undefined, false, [])?.text,
    ).toBe("The model changed in another window.")
    expect(
      modelPickerNote({ ...pick, state: "unknown" }, undefined, false, [])?.text,
    ).toBe("The model change isn’t confirmed. Sending checks it first.")
    expect(
      modelPickerNote(
        { ...pick, state: "unknown", code: "turn_running" },
        undefined,
        false,
        [],
      ),
    ).toBeUndefined()
    expect(
      modelPickerNote({ ...pick, state: "asking" }, undefined, true, []),
    ).toBeUndefined()
  })

  it("reports source recovery and when the new model takes effect", () => {
    const pending = {
      requestId: "r",
      requestedModel: "astra",
      status: "recovery_required",
    } as const
    expect(modelPickerNote(undefined, { pending }, false, [])?.text).toBe(
      "The change to astra isn’t confirmed. Sending checks it first.",
    )
    expect(modelPickerNote(undefined, { effect: "nextTurn" }, false, [])?.text).toBe(
      "Model and thinking. Applies to the next turn.",
    )
    expect(
      modelPickerNote(undefined, { effect: "subsequentResponses" }, false, [])?.text,
    ).toBe("Model and thinking. Applies to subsequent responses.")
  })
})
