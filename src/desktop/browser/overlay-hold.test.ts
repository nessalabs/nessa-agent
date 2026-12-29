// @vitest-environment jsdom
import { expect, it, vi } from "vitest"
import { createOverlayHold } from "./overlay-hold"

it("[LINKPOP-008|unit|when-free] tells a waiting pop-up once, when the last page beneath lets it go", () => {
  const { hold, whenFree } = createOverlayHold()
  const overlay = document.createElement("div")
  const at = vi.fn()
  whenFree(overlay, at)
  expect(at).toHaveBeenCalledOnce()

  hold("left", [overlay])
  hold("right", [overlay])
  const later = vi.fn()
  const never = vi.fn()
  whenFree(overlay, later)
  whenFree(overlay, never)()
  hold("left", [])
  expect(later).not.toHaveBeenCalled()
  hold("right", [])
  hold("right", [overlay])
  hold("right", [])
  expect(later).toHaveBeenCalledOnce()
  expect(never).not.toHaveBeenCalled()
})
