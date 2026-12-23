// @vitest-environment jsdom
import script from "virtual:nessa-page-client"
import { describe, expect, it, vi } from "vitest"
import type { NessaPage } from "@nessa/client"
import { sandboxedDocument } from "../ui/sandboxed-document-frame"

function openPage(theme: "light" | "dark") {
  const tokens = { theme, tokens: { "--border": "red" } } as const
  const html = sandboxedDocument("<p>page</p>", tokens, undefined, script)
  document.open()
  document.write("<!doctype html><html><head></head><body></body></html>")
  document.close()
  const parsed = new DOMParser().parseFromString(html, "text/html")
  const style = parsed.getElementById("nessa-host-tokens")
  if (style) document.head.append(document.importNode(style, true))
  const code = [...parsed.scripts].find((each) => each.text.includes("nessa-client-"))
  const posted: unknown[] = []
  vi.spyOn(window, "postMessage").mockImplementation((message: unknown) => {
    posted.push(message)
  })
  const own = document.createElement("script")
  Object.defineProperty(document, "currentScript", { value: own, configurable: true })
  new Function(code?.text ?? "")()
  return {
    nessa: (window as unknown as { nessa: NessaPage }).nessa,
    posted,
    after: parsed.body.textContent?.trim(),
  }
}

describe("the client as a page is given it", () => {
  it("[PAGECLIENT-001|test|there-before-the-page] is on the window, reads the theme it was opened in, and has said nothing", () => {
    const { nessa, posted } = openPage("dark")
    expect(nessa.theme).toBe("dark")
    expect(nessa.context).toBeUndefined()
    expect(posted).toEqual([])
    void nessa.client.appRecords.list()
    expect(posted).toEqual([
      expect.objectContaining({
        method: "nessa/call",
        params: { method: "record.list", params: {} },
      }),
    ])
  })

  it("[CALL-009|test|page-size] stays under its limit", () => {
    expect(new TextEncoder().encode(script).length).toBeLessThan(562_000)
  })

  it("[CALL-009|test|page-has-no-node] reads no file and opens no socket", () => {
    expect(script).not.toMatch(
      /node:|browser-external|\bnew WebSocket\b|\bprocess\.env\b/u,
    )
  })

  it("[PAGECLIENT-001|test|script-cannot-end-early] leaves the page's own markup whole after it", () => {
    expect(openPage("light").after).toBe("page")
    const html = sandboxedDocument(
      "<p>page</p>",
      undefined,
      undefined,
      'a="</script><!--"',
    )
    const parsed = new DOMParser().parseFromString(html, "text/html")
    expect(parsed.body.textContent?.trim()).toBe("page")
  })

  it("[PAGECLIENT-006|test|tokens-follow-theme] rewrites the tokens it was opened with", () => {
    const { nessa } = openPage("light")
    window.dispatchEvent(
      new MessageEvent("message", {
        source: window,
        data: {
          jsonrpc: "2.0",
          method: "nessa/host-context",
          params: { theme: "dark", tokens: { "--border": "blue" } },
        },
      }),
    )
    expect(document.getElementById("nessa-host-tokens")?.textContent).toBe(
      ":root{color-scheme:dark;--border:blue;}",
    )
    expect(nessa.theme).toBe("dark")
  })
})
