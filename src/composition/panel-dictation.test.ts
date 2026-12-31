// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const host = vi.hoisted(() => ({ readModel: vi.fn(async () => ({})) }))
const spoken = vi.hoisted(() => ({
  away: vi.fn(),
  phase: "idle",
  changed: [] as (() => void)[],
}))
const elsewhere = vi.hoisted(() => ({ listens: () => {} }))
vi.mock("../host", async (original) => ({
  ...(await original<typeof import("../host")>()),
  onSpeechElsewhere: async (handler: () => void) => {
    elsewhere.listens = handler
  },
}))
vi.mock("../dictation/adapters/host-speech", () => ({ hostSpeech: host }))
vi.mock("../dictation/adapters/lazy-dictation", () => ({
  lazyDictation: () => ({
    away: spoken.away,
    snapshot: () => ({ phase: spoken.phase }),
    subscribe: (listener: () => void) => spoken.changed.push(listener),
  }),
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

it("[DICTATE-005|test|closed-panel-stops-listening] listening again clears what went wrong before, but not a microphone that may be on", () => {
  const { notices } = panelDictation(() => 0)
  const listens = () => {
    spoken.phase = "listening"
    for (const changed of spoken.changed) changed()
  }
  const notice = { title: "Refused", body: "Allow it." }
  notices.tell(notice)
  listens()
  expect(notices.current()).toBeNull()
  notices.keep(notice)
  listens()
  notices.tell({ title: "Busy", body: "Try again." })
  expect(notices.current()).toBe(notice)
  notices.dismiss()
  expect(notices.current()).toBeNull()
})

it("[DICTATE-005|test|other-window-takes-over] the panel finishes what it hears when another window starts to listen", () => {
  spoken.away.mockClear()
  panelDictation(() => 0)
  elsewhere.listens()
  expect(spoken.away).toHaveBeenCalledOnce()
})
