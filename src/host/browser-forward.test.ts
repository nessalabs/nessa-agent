import { expect, it, vi } from "vitest"
import { createBrowserForwards } from "./browser-forward"
import { onBrowserForwardClosed, startBrowserForward, stopBrowserForward } from "./window"

vi.mock("./window", () => ({
  onBrowserForwardClosed: vi.fn(async () => () => {}),
  startBrowserForward: vi.fn(async () => 51000),
  stopBrowserForward: vi.fn(async () => {}),
}))

it("lets a closed tab detach from a shared listener while another tab uses it", async () => {
  const forwards = createBrowserForwards()
  const authorize = vi.fn(async () => ({
    endpoint: "wss://gateway.test",
    ticket: "test",
  }))
  const first = forwards.acquire("same", 3000, authorize)
  const second = forwards.acquire("same", 3000, authorize)
  expect(await Promise.all([first.local, second.local])).toEqual([51000, 51000])
  expect(authorize).toHaveBeenCalledOnce()
  expect(onBrowserForwardClosed).toHaveBeenCalledOnce()
  first.release()
  await first.closed
  expect(stopBrowserForward).not.toHaveBeenCalled()
  second.release()
  await second.closed
  expect(stopBrowserForward).toHaveBeenCalledWith(
    vi.mocked(startBrowserForward).mock.calls[0][0],
  )
})
