import { describe, expect, it } from "vitest"
import { customSearchTemplate } from "./browser-address"
import { parseSearchEngine, templateOf } from "./search-engine"

describe("the browser search engine", () => {
  it("keeps a built-in engine and a custom template with one %s", () => {
    expect(templateOf(parseSearchEngine(null))).toBe("https://www.google.com/search?q=%s")
    expect(templateOf(parseSearchEngine('{"id":"bing"}'))).toBe(
      "https://www.bing.com/search?q=%s",
    )
    expect(templateOf(parseSearchEngine("nope"))).toBe(
      "https://www.google.com/search?q=%s",
    )
    const custom = "https://example.com/search?q=%s"
    expect(
      templateOf(parseSearchEngine(JSON.stringify({ id: "custom", template: custom }))),
    ).toBe(custom)
    expect(
      parseSearchEngine(
        JSON.stringify({ id: "custom", template: "https://example.com/%s/%s" }),
      ),
    ).toEqual({
      id: "google",
    })
    expect(customSearchTemplate("https://example.com/search?q=%s")).toBe(
      "https://example.com/search?q=%s",
    )
    expect(customSearchTemplate("https://user:pass@example.com/?q=%s")).toBeNull()
    expect(customSearchTemplate("file:///tmp/%s")).toBeNull()
  })
})
