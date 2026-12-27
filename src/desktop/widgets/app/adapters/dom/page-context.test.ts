// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest"
import { readPageContext } from "./page-context"

afterEach(() => {
  document.documentElement.removeAttribute("style")
})

describe("the page's context", () => {
  it("names each token the page sets by MCP Apps' variable, and no other", () => {
    document.documentElement.style.setProperty("--foreground", "#171717")
    document.documentElement.style.setProperty("--radius-md", "8px")
    document.documentElement.style.setProperty("--unrelated", "1px")
    const page = readPageContext(document, "desktop")
    expect(page.styles).toEqual({
      "--color-text-primary": "#171717",
      "--color-background-inverse": "#171717",
      "--border-radius-md": "8px",
    })
    expect(page.platform).toBe("desktop")
    expect(page.timeZone).toBe(Intl.DateTimeFormat().resolvedOptions().timeZone)
  })

  it("says nothing of a token the page does not set", () => {
    expect(readPageContext(document, "web").styles).toEqual({})
  })
})
