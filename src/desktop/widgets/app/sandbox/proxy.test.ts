// @vitest-environment jsdom
import { expect, it, vi } from "vitest"

import page from "./proxy.html?raw"

const script = /<script>([\s\S]*)<\/script>/.exec(page)?.[1] ?? ""

it("[CHATVIEW-021|test|theme-while-loading] a page is told the newest theme once it loaded, also when it changed before", () => {
  let hears: (event: unknown) => void = () => {}
  const host = { postMessage: vi.fn() }
  const window = {
    parent: host,
    addEventListener: (kind: string, listener: (event: unknown) => void) => {
      if (kind === "message") hears = listener
    },
  }
  new Function("window", script)(window)
  const says = (method: string, params: object) =>
    hears({ source: host, origin: "http://nessa", data: { method, params } })
  says("ui/notifications/sandbox-resource-ready", {
    html: "<p>Page</p>",
    policy: "default-src 'none'",
    scheme: "dark",
    checkWithin: 10_000,
  })
  const app = document.querySelector("iframe")
  const post = vi.spyOn(app?.contentWindow as Window, "postMessage")
  const themes = () =>
    post.mock.calls.flatMap(([said]) => (said.params.theme ? [said.params.theme] : []))

  says("nessa/host-context", { theme: "dark" })
  says("nessa/host-context", { theme: "light" })
  post.mockClear()
  app?.dispatchEvent(new Event("load"))
  expect(themes()).toEqual(["light"])
  app?.dispatchEvent(new Event("load"))
  expect(themes()).toEqual(["light"])
  app?.remove()
})
