// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { PasskeyFallback } from "./passkey-fallback"

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
env.IS_REACT_ACT_ENVIRONMENT = true

const host = document.createElement("div")
document.body.append(host)
const root = createRoot(host)

afterEach(() => {
  act(() => {
    root.render(null)
  })
})

it("passkey fallback opens the system browser", () => {
  let opened = 0
  act(() => {
    root.render(
      <PasskeyFallback
        onOpen={() => {
          opened += 1
        }}
      />,
    )
  })
  const status = host.querySelector("[role=status]")
  expect(status?.textContent).toBe(
    "Passkeys aren't available in this build. Open in your browser",
  )
  const button = status?.querySelector("button")
  expect(button?.textContent).toBe("Open in your browser")
  expect(button?.className ?? "").toBe("")
  act(() => {
    button?.dispatchEvent(new MouseEvent("click", { bubbles: true }))
  })
  expect(opened).toBe(1)
})
