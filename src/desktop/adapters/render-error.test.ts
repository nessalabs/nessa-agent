import { afterEach, expect, it, vi } from "vitest"
import { reportWithComponents } from "./render-error"

afterEach(() => vi.unstubAllGlobals())

it.each([
  {
    browser: "WebKit",
    header: [],
    frames: [
      "throwsInChild@http://localhost/src/child.tsx:12:7",
      "renderParent@http://localhost/src/parent.tsx:24:3",
    ],
    componentStack:
      "\nChild@http://localhost/src/child.tsx:10:1\nParent@http://localhost/src/parent.tsx:22:1",
  },
  {
    browser: "Chromium",
    header: ["TypeError: render failed"],
    frames: [
      "    at throwsInChild (http://localhost/src/child.tsx:12:7)",
      "    at renderParent (http://localhost/src/parent.tsx:24:3)",
    ],
    componentStack:
      "\n    at Child (http://localhost/src/child.tsx:10:1)\n    at Parent (http://localhost/src/parent.tsx:22:1)",
  },
])(
  "preserves the $browser throw site when adding the component chain",
  ({ header, frames, componentStack }) => {
    const report = vi.fn()
    vi.stubGlobal("reportError", report)
    const error = new TypeError("render failed")
    error.stack = [...header, ...frames].join("\n")

    reportWithComponents(error, { componentStack })

    expect(report).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        name: "TypeError",
        message: "render failed (in Child < Parent)",
        cause: error,
        stack: ["TypeError: render failed (in Child < Parent)", ...frames].join("\n"),
      }),
    )
  },
)
