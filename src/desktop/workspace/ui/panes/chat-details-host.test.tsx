// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("./chat-details-card", () => {
  throw new TypeError("Failed to fetch")
})

const closed = vi.hoisted(() => vi.fn())
vi.mock("../../adapters/store/hooks", () => ({ useWorkspaceDispatch: () => closed }))

import { ChatDetailsHost } from "./chat-details-host"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  vi.spyOn(console, "error").mockImplementation(() => {})
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.restoreAllMocks()
})

const failure = () => host.querySelector('[data-surface-load="failed"]')

it("closes for good when its code did not load", async () => {
  const draw = (card: "outputs" | null) =>
    root.render(
      <ChatDetailsHost
        id="details"
        sessionId="chat"
        card={card as Parameters<typeof ChatDetailsHost>[0]["card"]}
      />,
    )
  closed.mockImplementation(() => draw(null))
  await act(async () => draw("outputs"))
  await vi.waitFor(() => expect(failure()).not.toBeNull())
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(closed).toHaveBeenCalledOnce()
  expect(failure()).toBeNull()
  await act(async () => draw("outputs"))
  expect(failure()).not.toBeNull()
})

it("shows no failure for a card closed before its code failed to load", async () => {
  const draw = (card: "outputs" | null) =>
    root.render(
      <ChatDetailsHost
        id="details"
        sessionId="chat"
        card={card as Parameters<typeof ChatDetailsHost>[0]["card"]}
      />,
    )
  await act(async () => draw("outputs"))
  await act(async () => draw(null))
  expect(failure()).toBeNull()
})
