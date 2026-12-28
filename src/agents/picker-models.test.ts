import { describe, expect, it } from "vitest"
import { pickerModels } from "./picker-models"

describe("the models a picker shows", () => {
  const models = [
    { modelId: "new" },
    { modelId: "old", unlisted: true as const },
    { modelId: "older", unlisted: true as const },
  ]
  const shown = (inUse?: string) =>
    pickerModels(models, (model) => model.modelId === inUse).map((model) => model.modelId)

  it("leaves out what the agent no longer lists (CATALOG-038)", () => {
    expect(shown()).toEqual(["new"])
    expect(shown("new")).toEqual(["new"])
  })

  it("keeps the one in use (CATALOG-038)", () => {
    expect(shown("old")).toEqual(["new", "old"])
  })
})
