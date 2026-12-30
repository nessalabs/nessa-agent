import { afterEach, expect, it, vi } from "vitest"
import { ModelGone } from "../application/ports"
import { heardWordsOf, hostSpeech, modelStateOf, soundBytes } from "./host-speech"

const asked = vi.hoisted(() => ({ open: vi.fn(), hear: vi.fn() }))
vi.mock("../../../host", () => ({
  openSpeech: asked.open,
  hearSpeech: asked.hear,
}))

afterEach(() => vi.resetAllMocks())

it("reads each model state the host tells, and nothing else", () => {
  const getting = { kind: "getting", received: 1, total: 2 }
  expect(modelStateOf(getting)).toEqual(getting)
  expect(modelStateOf({ kind: "ready", extra: 1 })).toEqual({ kind: "ready" })
  expect(modelStateOf({ kind: "missing", problem: "damaged" }).kind).toBe("missing")
  expect(modelStateOf({ kind: "missing", problem: "toString" })).toEqual({
    kind: "missing",
    problem: null,
  })
  for (const value of [null, "ready", {}, { kind: "getting", received: "1", total: 2 }])
    expect(() => modelStateOf(value)).toThrow()
})

it("refuses an answer that is not words", () => {
  expect(heardWordsOf({ settled: "a", open: "b" })).toEqual({ settled: "a", open: "b" })
  for (const value of [undefined, { settled: "a" }, { settled: 1, open: "" }])
    expect(() => heardWordsOf(value)).toThrow()
})

it("sends sound as little-endian bytes", async () => {
  asked.hear.mockResolvedValue({ settled: "", open: "" })
  await hostSpeech.hear("t", Int16Array.of(1, -2))
  expect(asked.hear).toHaveBeenCalledWith("t", Uint8Array.of(1, 0, 254, 255))
  expect(soundBytes(new Int16Array())).toHaveLength(0)
})

it("tells a missing model from any other failure", async () => {
  asked.open.mockRejectedValueOnce("no-model").mockRejectedValueOnce("failed")
  await expect(hostSpeech.open("t")).rejects.toBeInstanceOf(ModelGone)
  await expect(hostSpeech.open("t")).rejects.toThrow("failed")
})
