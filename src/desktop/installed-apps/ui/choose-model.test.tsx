// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import type { PickedModel } from "../model/app-pick"
import ChooseModel from "./choose-model"

interface Drawn {
  onOpenChange: (open: boolean) => void
  onChange: (model: { provider: string; modelId: string }, level?: string) => void
}

const { drawn } = vi.hoisted(() => ({ drawn: { now: undefined as Drawn | undefined } }))

vi.mock("../../ui/catalogue-model-picker", () => ({
  CatalogueModelPicker: (props: Drawn) => {
    drawn.now = props
    return null
  },
}))
vi.mock("../../workspace/adapters/store/hooks", () => ({
  useWorkspaceSelector: () => models,
}))

const models = [{ provider: "anthropic", modelId: "one", displayName: "One" }]

afterEach(() => vi.unstubAllGlobals())

async function asked() {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const onDone = vi.fn<(picked: PickedModel | null) => void>()
  await act(async () =>
    createRoot(document.createElement("div")).render(<ChooseModel onDone={onDone} />),
  )
  return onDone
}

it("[APPPICK-001|unit|closed-is-null] tells null when nothing was chosen", async () => {
  const onDone = await asked()
  act(() => drawn.now?.onOpenChange(false))
  expect(onDone).toHaveBeenCalledWith(null)
})

it("[APPPICK-001|unit|level-counts] tells the model whose thinking level was set before it closed", async () => {
  const onDone = await asked()
  act(() => drawn.now?.onChange({ provider: "anthropic", modelId: "one" }, "high"))
  act(() => drawn.now?.onOpenChange(false))
  expect(onDone).toHaveBeenCalledWith({
    provider: "anthropic",
    modelId: "one",
    name: "One",
    agent: "claude",
    level: "high",
  })
})
