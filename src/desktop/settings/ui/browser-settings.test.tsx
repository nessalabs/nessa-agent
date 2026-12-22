// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { searchEnginePreference } from "../../browser/search-engine"
import type { CookieHelpersSource } from "../adapters/cookie-helpers-source"
import { BrowserTab } from "./browser-settings"
import { CookieHelpersContext } from "./settings-wiring"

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

  const helperRows = () =>
    [...host.querySelectorAll<HTMLElement>("[data-cookie-helper]")].map((row) => [
      row.getAttribute("data-cookie-helper"),
      row.textContent,
    ])
  const withHelpers = (source: CookieHelpersSource | undefined) =>
    act(async () =>
      root.render(
        <CookieHelpersContext.Provider value={source}>
          <BrowserTab />
        </CookieHelpersContext.Provider>,
      ),
    )

  it("lists each sign-in cookie helper with its hosts and state in its own words", async () => {
    await withHelpers({
      read: async () => ({
        kind: "helpers",
        helpers: [
          { hosts: ["github.com", "gitlab.com"], state: "ready" },
          { hosts: ["github.com"], state: "missing" },
          { hosts: ["example.com"], state: "failed" },
        ],
      }),
    })
    expect(helperRows()).toEqual([
      ["ready", "github.com, gitlab.comSign-in cookie helperReady"],
      ["missing", "github.comSign-in cookie helperHelper not found"],
      ["failed", "example.comSign-in cookie helperLast run failed"],
    ])
    expect(
      [...host.querySelectorAll(".settings-cookie-helper-state")].map((state) =>
        state.hasAttribute("data-problem"),
      ),
    ).toEqual([false, true, true])
  })

  it("lists no helper rows for a refused read, or without a source", async () => {
    await withHelpers({
      read: async () => ({ kind: "refused", code: "unavailable", message: "No" }),
    })
    expect(host.querySelector("[data-setting='browser-sign-out']")).not.toBeNull()
    expect(helperRows()).toEqual([])
    await withHelpers(undefined)
    expect(host.querySelector("[data-setting='browser-sign-out']")).not.toBeNull()
    expect(helperRows()).toEqual([])
  })

  it("reads no cookie helpers in the desktop app until composition provides a source", async () => {
    ;(window as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__ = {}
    vi.resetModules()
    try {
      const { createElement } = await import("react")
      const { renderToStaticMarkup } = await import("react-dom/server")
      const { useCookieHelpers } = await import("./browser-settings")
      const Probe = () => useCookieHelpers().kind
      expect(renderToStaticMarkup(createElement(Probe))).toBe("absent")
    } finally {
      delete (window as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__
      vi.resetModules()
    }
  })
})
