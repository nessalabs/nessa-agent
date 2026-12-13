// @vitest-environment jsdom
import { createRoot } from "react-dom/client"
import { act, type ReactNode } from "react"
import { expect, it } from "vitest"
import { DownloadList } from "./browser-downloads"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
import { HistoryList } from "./browser-history"

function render(node: ReactNode) {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  act(() => root.render(node))
  return host
}

it("lists a download in plain text", () => {
  const host = render(
    <DownloadList
      rows={[{ id: "d1", name: "notes.pdf", state: "saving", canOpen: false }]}
      onClose={() => undefined}
      onOpen={() => undefined}
      onReveal={() => undefined}
      onClear={() => undefined}
      onClearAll={() => undefined}
    />,
  )
  void host
  const dialog = document.querySelector(".workspace-browser-downloads")
  expect(dialog?.textContent).toContain("Downloads")
  expect(dialog?.textContent).toContain("notes.pdf")
  expect(dialog?.textContent).toContain("Saving")
  expect(
    dialog?.querySelector("[class*='badge'], [class*='pill'], [class*='chip']"),
  ).toBeNull()
})

it("asks for one site permission in a sentence", () => {
  const host = render(
    <PermissionPrompt
      origin="https://example.com"
      prompt="camera"
      onAllow={() => undefined}
      onDeny={() => undefined}
    />,
  )
  expect(host.textContent).toContain("https://example.com wants the camera")
  expect(host.textContent).toContain("Allow")
  expect(host.textContent).toContain("Deny")
})

it("shows a remembered answer as a line", () => {
  const host = render(
    <PermissionMemory
      rows={[{ prompt: "camera", answer: "deny" }]}
      onReset={() => undefined}
    />,
  )
  expect(host.textContent).toContain("Camera denied")
  expect(host.textContent).toContain("Reset")
})

it("offers a visit and the omitted count", () => {
  const host = render(
    <HistoryList
      visits={[{ url: "https://example.com/a", title: "Example" }]}
      omitted={4}
      active={0}
      onPick={() => undefined}
    />,
  )
  expect(host.textContent).toContain("Example")
  expect(host.textContent).toContain("https://example.com/a")
  expect(host.textContent).toContain("4 older")
})
