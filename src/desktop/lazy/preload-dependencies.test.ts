import { describe, expect, it } from "vitest"
import { preloadedWithLazyChunk } from "./preload-dependencies"

const dependencies = [
  "assets/app-view-a1.js",
  "assets/app-view-b2.css",
  "assets/bridge-c3.js",
]

describe("preloadedWithLazyChunk", () => {
  it("keeps every startup preload the page itself lists", () => {
    expect(
      preloadedWithLazyChunk("assets/desktop.js", dependencies, { hostType: "html" }),
    ).toEqual(dependencies)
  })

  it("leaves a lazy chunk's scripts to its import and keeps its stylesheets", () => {
    expect(
      preloadedWithLazyChunk("assets/desktop.js", dependencies, { hostType: "js" }),
    ).toEqual(["assets/app-view-b2.css"])
  })
})
