// @vitest-environment jsdom
import { act } from "react"
import { afterEach, expect, it, vi } from "vitest"
import { SurfaceBoundary } from "../desktop/lazy/lazy-surface"
import { recordedRoot } from "./recorded-root"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

function Party(): never {
  throw new TypeError("Hide at six")
}

it("[DEVRUN-009|test|a-crashed-part] records a part that crashed once, with where it was drawn", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  vi.stubGlobal("reportError", (error: unknown) =>
    window.dispatchEvent(new ErrorEvent("error", { error, cancelable: true })),
  )
  const record = vi.fn(() => Promise.resolve())
  const container = document.createElement("div")
  const root = recordedRoot(container, record)
  await act(async () =>
    root.render(
      <SurfaceBoundary place="inline">
        <Party />
      </SurfaceBoundary>,
    ),
  )

  expect(container.textContent).toContain("stopped working")
  expect(record).toHaveBeenCalledExactlyOnceWith({
    message: "TypeError",
    details: expect.stringContaining("Drawn in: Party < SurfaceBoundary"),
  })
  expect(JSON.stringify(record.mock.calls)).not.toContain("Hide")
  await act(async () => root.unmount())
})
