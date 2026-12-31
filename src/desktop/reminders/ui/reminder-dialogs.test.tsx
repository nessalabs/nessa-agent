// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { PickTime } from "./reminder-dialogs"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

it("[CHATREMIND-008|test|a-time-that-passes-is-not-set] refuses a time that passed while the window was open, and says so", async () => {
  const nine = new Date(2026, 11, 31, 9).getTime()
  let now = nine - 500
  const onSet = vi.fn()
  const root = createRoot(document.body.appendChild(document.createElement("div")))
  await act(async () =>
    root.render(
      <ClockProvider now={() => now} elapsed={() => 0}>
        <PickTime until={nine} onSet={onSet} onClose={() => {}} />
      </ClockProvider>,
    ),
  )
  const set = () =>
    [...document.querySelectorAll("button")].find(
      (each) => each.textContent === "Set reminder",
    )
  expect(set()?.disabled).toBe(false)
  now = nine + 100
  await act(async () => set()?.click())
  expect(onSet).not.toHaveBeenCalled()
  await act(async () => vi.advanceTimersByTime(1_000))
  expect(set()?.disabled).toBe(true)
  expect(document.querySelector(".remind-says")?.textContent).toBe("That time has passed")
  await act(async () => root.unmount())
})
