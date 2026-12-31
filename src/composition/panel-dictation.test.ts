// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const host = vi.hoisted(() => ({ readModel: vi.fn(async () => ({})) }))
const spoken = vi.hoisted(() => ({
  away: vi.fn(),
}))
vi.mock("../dictation/adapters/host-speech", () => ({ hostSpeech: host }))
vi.mock("../dictation/adapters/lazy-dictation", () => ({
  lazyDictation: () => spoken,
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
  shows(true)
  expect(spoken.away).toHaveBeenCalledOnce()
  expect(host.readModel).not.toHaveBeenCalled()
  shows(false)
  expect(host.readModel).toHaveBeenCalledOnce()
})
