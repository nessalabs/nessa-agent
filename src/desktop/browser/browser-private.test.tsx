import type { ReactNode } from "react"
// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { previewPane } from "../../host/window"
import { BrowserView } from "./browser-view"
import { ClockProvider } from "../../clock"
import type { DownloadRow } from "./browser-everyday"

const ticks = 0
const clockNow = () => ticks
const historyAsks = vi.fn()
const downloadHandlers: Array<
  (event: { private: boolean; rows: DownloadRow[] }) => void
> = []

vi.mock("../../host/window", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../host/window")>()),
  previewPane: vi.fn(),
  listenBrowserPopup: vi.fn(async () => () => {}),
  listenBrowserBlocked: vi.fn(async () => () => {}),
  listenBrowserPasskey: vi.fn(async () => () => {}),
}))

vi.mock("./browser-everyday", async () => {
  const actual =
    await vi.importActual<typeof import("./browser-everyday")>("./browser-everyday")
  return {
    ...actual,
    listHistory: async (query: string) => {
      historyAsks(query)
      return { rows: [], more: false }
    },
    listenDownloads: async (
      handler: (event: { private: boolean; rows: DownloadRow[] }) => void,
    ) => {
      downloadHandlers.push(handler)
      return () => {}
    },
  }
})

function show(node: ReactNode, root: ReturnType<typeof createRoot>) {
  root.render(
    <ClockProvider now={clockNow} elapsed={clockNow}>
      {node}
    </ClockProvider>,
  )
}

const invoke = vi.mocked(previewPane)
const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let previous: boolean | undefined
let host: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  previous = env.IS_REACT_ACT_ENVIRONMENT
  env.IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers()
  invoke.mockReset()
  invoke.mockResolvedValue(null)
  downloadHandlers.length = 0
  historyAsks.mockReset()
  host = document.createElement("main")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  env.IS_REACT_ACT_ENVIRONMENT = previous
  vi.useRealTimers()
})

it("clears a private download when private is turned off", async () => {
  await act(async () =>
    show(<BrowserView initialUrl="https://example.com/secret" />, root),
  )
  const press = (label: string) => {
    const button = host.querySelector<HTMLButtonElement>(
      label === "Private"
        ? ".workspace-browser-private"
        : `button[aria-label="${label}"]`,
    )
    if (!button) throw Error(`${label} is missing`)
    button.click()
  }
  await act(async () => press("Private"))
  await act(async () => press("Downloads"))
  expect(downloadHandlers.length).toBeGreaterThan(0)
  await act(async () => {
    for (const handler of downloadHandlers)
      handler({
        private: true,
        rows: [{ id: "d1", name: "secret.pdf", state: "saved", canOpen: true }],
      })
  })
  expect(document.body.textContent).toContain("secret.pdf")
  await act(async () => press("Private"))
  expect(document.body.textContent).not.toContain("secret.pdf")
})

it("opens a new private tab from a page and turns an empty tab private in place", async () => {
  const opened: Array<[string, boolean | undefined]> = []
  const changes: boolean[] = []
  await act(async () =>
    show(
      <BrowserView
        initialUrl="https://example.com/page"
        onOpenTab={(url, priv) => opened.push([url, priv])}
        onPrivateChange={(priv) => changes.push(priv)}
      />,
      root,
    ),
  )
  const privateButton = () =>
    host.querySelector<HTMLButtonElement>(".workspace-browser-private")
  await act(async () => privateButton()?.click())
  expect(opened).toEqual([["", true]])
  expect(changes).toEqual([])
  expect(privateButton()?.getAttribute("aria-pressed")).toBe("false")
  await act(async () => root.unmount())
  root = createRoot(host)
  await act(async () =>
    show(
      <BrowserView
        initialUrl=""
        onOpenTab={(url, priv) => opened.push([url, priv])}
        onPrivateChange={(priv) => changes.push(priv)}
      />,
      root,
    ),
  )
  await act(async () => privateButton()?.click())
  expect(opened).toEqual([["", true]])
  expect(changes).toEqual([true])
})

it("never lists regular history in a private tab's address bar", async () => {
  const openAddress = async () => {
    const rest = host.querySelector<HTMLButtonElement>('button[aria-label="Web address"]')
    if (!rest) throw Error("Web address is missing")
    await act(async () => rest.click())
  }
  await act(async () => show(<BrowserView initialUrl="https://example.com/page" />, root))
  await openAddress()
  expect(historyAsks).toHaveBeenCalledWith("")
  historyAsks.mockReset()
  await act(async () => root.unmount())
  root = createRoot(host)
  await act(async () =>
    show(<BrowserView initialUrl="https://example.com/secret" privateTab />, root),
  )
  await openAddress()
  expect(historyAsks).not.toHaveBeenCalled()
})
