// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import type { AgentView } from "../model/agent-view"
import { AgentViewCard, loadFactCards } from "./agent-view"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const NOW = Date.parse("2026-12-30T17:20:00-08:00")
let nowMs = NOW
let host: HTMLDivElement
let root: Root

beforeAll(loadFactCards)

beforeEach(() => {
  vi.useFakeTimers()
  nowMs = NOW
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }))
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

const show = (view: Partial<AgentView>) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => nowMs} elapsed={() => nowMs - NOW}>
        <AgentViewCard
          view={{
            viewId: "a",
            version: "1.0",
            state: "open",
            kind: "message",
            fallback: "",
            ...view,
          }}
          onPress={() => {}}
          onTimer={async () => {}}
        />
      </ClockProvider>,
    ),
  )
const later = (ms: number) =>
  act(async () => {
    nowMs += ms
    await vi.advanceTimersByTimeAsync(60_000)
  })

const HOUR = 3_600_000
const weather: Partial<AgentView> = {
  kind: "weather",
  weather: {
    place: "Vancouver",
    unit: "C",
    hours: [
      { at: "2026-12-30T17:00:00-08:00", temperature: 9, sky: "cloudy" },
      { at: "2026-12-30T18:00:00-08:00", temperature: 8, sky: "drizzle" },
      { at: "2026-12-30T19:00:00-08:00", temperature: 7, sky: "heavy_rain" },
    ],
  },
}
const shown = () => host.querySelector("[aria-live]")?.textContent
const pressed = () =>
  [...host.querySelectorAll("button")].map(
    (each) => each.getAttribute("aria-pressed") === "true",
  )

it("stands on the hour that is now until the person picks one, then gets small (CHATVIEW-038)", async () => {
  await show(weather)
  expect(shown()).toMatch(/^Cloudy at 5/)
  await later(HOUR)
  expect(shown()).toMatch(/^A few drops at 6/)
  await act(async () => host.querySelectorAll("button")[2]?.click())
  expect(shown()).toMatch(/^Heavy rain at 7/)
  expect(pressed()).toEqual([false, false, true])
  expect(host.textContent).toContain("7°")
  await show({ ...weather, version: "2.0" })
  expect(shown()).toMatch(/^A few drops at 6/)
  await later(2 * HOUR)
  expect(host.querySelector("[data-weather=over]")).not.toBeNull()
  expect(host.textContent).toMatch(/^Weather in Vancouver5.*to 7/)
  expect(host.querySelector("button")).toBeNull()
})

it("counts a flight down and says that it landed only when told (CHATVIEW-039)", async () => {
  const flight: AgentView["flight"] = {
    who: "Maya",
    number: "AC 121",
    from: { code: "YVR", city: "Vancouver" },
    to: { code: "YYZ", city: "Toronto" },
    departs: "2026-12-30T18:20:00-08:00",
    lands: "2026-12-31T00:20:00-05:00",
    gate: "B22",
    status: "on_time",
  }
  const how = () => host.querySelector("[data-flight]")?.getAttribute("data-flight")
  await show({ kind: "flight", flight })
  expect(host.textContent).toContain("Leaves in 1 h")
  await later(HOUR)
  expect(host.textContent).toContain("Lands in 3 h")
  expect(how()).toBe("underway")
  await later(3 * HOUR)
  expect(how()).toBe("due")
  expect(host.textContent).toMatch(/^Maya was due to landGate B22, (12|00|0):20/)
  await show({ kind: "flight", flight: { ...flight, status: "landed" } })
  expect(host.textContent).toMatch(/^Maya landed/)
})
