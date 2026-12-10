// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { reportWithComponents } from "./render-error"
import { RootBoundary } from "./root-boundary"

vi.mock("../../host", () => ({
  restartNessa: vi.fn(),
  quitNessa: vi.fn(),
}))

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  vi.spyOn(console, "error").mockImplementation(() => {})
  host = document.createElement("div")
  document.body.append(host)
  vi.stubGlobal("reportError", vi.fn())
  root = createRoot(host, { onCaughtError: reportWithComponents })
})

afterEach(async () => {
  await act(async () => root.unmount())
  Reflect.deleteProperty(navigator, "clipboard")
  host.remove()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

function Broken(): never {
  throw new TypeError("features.map is not a function")
}

it("[LOADFALL-002|test|window-tree-throws-after-mount] shows the startup screen, not a blank page, when the window's tree throws", async () => {
  const { restartNessa } = await import("../../host")
  const writeText = vi.fn(async () => {})
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText },
    configurable: true,
  })
  await act(async () =>
    root.render(
      <RootBoundary>
        <Broken />
      </RootBoundary>,
    ),
  )
  expect(host.querySelector("[data-nessa-startup-line]")?.textContent).toBe(
    "Nessa couldn’t start",
  )
  const code = host.querySelector<HTMLButtonElement>("[data-nessa-startup-code]")
  expect(code?.textContent).toBe("STARTUP_PAGE")
  expect(host.textContent).not.toContain("features.map")
  const logged = vi
    .mocked(console.error)
    .mock.calls.map((call) => call.map(String).join(" "))
    .join("\n")
  expect(logged).toContain(
    "[nessa] The window stopped: TypeError: features.map is not a function (in Broken",
  )

  expect(
    vi.mocked(globalThis.reportError).mock.calls.map(([error]) => String(error)),
  ).toEqual([expect.stringContaining("features.map is not a function (in Broken")])

  await act(async () => code?.click())
  expect(writeText).toHaveBeenCalledWith(
    expect.stringMatching(
      /^STARTUP_PAGE\nTypeError: features\.map is not a function \(in Broken/,
    ),
  )

  await act(async () =>
    host
      .querySelector<HTMLButtonElement>('[data-nessa-startup-action="restart"]')
      ?.click(),
  )
  expect(restartNessa).toHaveBeenCalledTimes(1)
  expect(document.documentElement.dataset.nessaMounted).toBe("1")
})

it("renders its children while they render", async () => {
  await act(async () =>
    root.render(
      <RootBoundary>
        <p>window</p>
      </RootBoundary>,
    ),
  )
  expect(host.textContent).toBe("window")
})
