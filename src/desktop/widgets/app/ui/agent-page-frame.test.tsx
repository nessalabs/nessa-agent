// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { agentPageFrame } from "./agent-page-frame"

vi.mock("./agent-page", () => {
  throw new Error("the file is gone")
})

it("shows the failure in the card when the page's code cannot be loaded (CHATVIEW-020)", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const Frame = agentPageFrame({} as Parameters<typeof agentPageFrame>[0])
  const place = document.body.appendChild(document.createElement("div"))
  const root = createRoot(place)
  await act(async () =>
    root.render(
      <>
        <p>the chat</p>
        <Frame html="" title="Counter" onLeft={() => {}} />
      </>,
    ),
  )
  await vi.waitFor(() => expect(place.querySelector("button")).not.toBeNull())
  expect(place.textContent).toMatch(/^the chat./)
  await act(async () => root.unmount())
  place.remove()
})
