// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { DictationPhase } from "../dictation/model/dictation"

const host = vi.hoisted(() => ({ readModel: vi.fn(async () => ({})) }))
const spoken = vi.hoisted(() => ({
  phase: "idle",
  done: vi.fn(),
  cancel: vi.fn(),
}))
vi.mock("../dictation/adapters/host-speech", () => ({ hostSpeech: host }))
vi.mock("../dictation/adapters/lazy-dictation", () => ({
  lazyDictation: () => ({ ...spoken, snapshot: () => ({ phase: spoken.phase }) }),
}))

const { panelDictation } = await import("./panel-dictation")

let isHidden = false
const shows = (hidden: boolean) => {
  isHidden = hidden
  document.dispatchEvent(new Event("visibilitychange"))
}

beforeEach(() => {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden })
})
afterEach(() => {
  Reflect.deleteProperty(document, "hidden")
})

it("[DICTATE-005|test|closed-panel-stops-listening] a panel that closes stops listening, and looks for the model when it opens", () => {
  panelDictation(() => 0)
  const says = (phase: DictationPhase) => {
    spoken.phase = phase
    shows(true)
    return [spoken.done.mock.calls.length, spoken.cancel.mock.calls.length]
  }
  expect(says("listening")).toEqual([1, 0])
  expect(says("asking")).toEqual([1, 1])
  expect(host.readModel).not.toHaveBeenCalled()
  shows(false)
  expect(host.readModel).toHaveBeenCalledOnce()
})
