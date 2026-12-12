// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { searchEnginePreference } from "../../browser/search-engine"
import { BrowserTab } from "./browser-settings"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  localStorage.clear()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

describe("Settings Browser", () => {
  it("offers search and sign-out, and no network or agent controls", async () => {
    await act(async () => root.render(<BrowserTab />))
    const text = host.textContent ?? ""
    expect(text).toContain("Search with")
    expect(text).toContain("Sign-ins")
    expect(text).toContain("Kept on this computer")
    expect(text).toContain("Sign out of all")
    expect(host.querySelector('[aria-label="Search with: Google"]')).not.toBeNull()
    for (const absent of [
      "Allowed sites",
      "Proxy",
      "Certificates",
      "Managed by",
      "Browser access",
    ]) {
      expect(text).not.toContain(absent)
    }
    expect(
      host
        .querySelector("[data-setting='browser-sign-out']")
        ?.hasAttribute("data-disabled"),
    ).toBe(true)
    act(() => searchEnginePreference.choose({ id: "duckduckgo" }))
    expect(host.querySelector('[aria-label="Search with: DuckDuckGo"]')).not.toBeNull()
  })
})
