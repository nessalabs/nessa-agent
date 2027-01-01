import { expect, it, vi } from "vitest"
import type { ModelRequest } from "../model/model-change"
import { askForModel, ModelNotChangedError } from "./ask-for-model"

const selection = { agent: "codex", modelId: "astra" }
const params = { sessionId: "chat", agent: "codex", model: "astra" }
const asked = (method: ModelRequest["attempt"]["method"]): ModelRequest => ({
  selection,
  attempt: { requestId: "r1", method },
})
const receipt = {
  requestId: "r1",
  model: "astra",
  approvalMode: "auto" as const,
  effect: "subsequentResponses" as const,
}
const switched = { requestId: "r1", applied: true, approvalMode: "auto" as const }

it("[CHATCORE-002|test|confirmed-then-read-then-sent] asks with the call its request names", async () => {
  const setModel = vi.fn(async () => receipt)
  const setAgent = vi.fn(async () => switched)
  const chat = { setModel, setAgent }
  expect(await askForModel(chat, "chat", asked("setModel"))).toEqual(receipt)
  expect(setModel).toHaveBeenCalledExactlyOnceWith(params, { requestId: "r1" })
  expect(setAgent).not.toHaveBeenCalled()
  expect(await askForModel(chat, "chat", asked("switchAgent"))).toEqual({
    ...receipt,
    effect: "nextTurn",
  })
  expect(setAgent).toHaveBeenCalledExactlyOnceWith(params, { requestId: "r1" })
  expect(setModel).toHaveBeenCalledOnce()
})

it("[CHATCORE-002|test|refused-unknown-and-waiting] tells a switch that was not made from an answer that does not say", async () => {
  const answering = async (answer: object) => {
    const chat = { setModel: vi.fn(), setAgent: vi.fn(async () => answer) }
    const failed = await askForModel(
      chat as unknown as Parameters<typeof askForModel>[0],
      "chat",
      asked("switchAgent"),
    ).catch((error: unknown) => error)
    expect(failed).toBeInstanceOf(ModelNotChangedError)
    return failed
  }
  expect(await answering({ requestId: "r1", applied: false })).toMatchObject({
    uncertain: false,
    code: "model_change_not_applied",
  })
  expect(await answering({ ...switched, requestId: "r2" })).toMatchObject({
    uncertain: true,
  })
  expect(await answering({ requestId: "r1", applied: true })).toMatchObject({
    uncertain: true,
  })
})
