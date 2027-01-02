// @vitest-environment jsdom
import { act, type ComponentProps } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import { RootBoundary } from "../../startup/ui/root-boundary"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../workspace/adapters/store/commands"
import { emptyTranscript, type TurnMessage } from "../workspace/model/transcript"
import { fakeSource, settle, testStore } from "../workspace/testing"
import type { RichText } from "../workspace/ui/transcript/rich-text"
import type { ThreeColumns } from "../workspace/ui/layouts/three-columns"
import type { ChatTray } from "../workspace/ui/tray/chat-tray"
import { DesktopWindow } from "./desktop-window"

const broken = vi.hoisted(() => ({ tray: false, text: true, layout: false }))

vi.mock("../workspace/ui/transcript/rich-text", async (original) => {
  const real = await original<{ RichText: typeof RichText }>()
  return {
    ...real,
    RichText: (props: ComponentProps<typeof RichText>) => {
      if (broken.text && JSON.stringify(props).includes("BOOM"))
        throw new Error("This message cannot be drawn.")
      return <real.RichText {...props} />
    },
  }
})
vi.mock("../workspace/ui/tray/chat-tray", async (original) => {
  const real = await original<{ ChatTray: typeof ChatTray }>()
  return {
    ...real,
    ChatTray: (props: ComponentProps<typeof ChatTray>) => {
      if (broken.tray) throw new Error("This chat cannot be drawn.")
      return <real.ChatTray {...props} />
    },
  }
})
vi.mock("../workspace/ui/layouts/three-columns", async (original) => {
  const real = await original<{ ThreeColumns: typeof ThreeColumns }>()
  return {
    ThreeColumns: (props: ComponentProps<typeof ThreeColumns>) => {
      if (broken.layout) throw new Error("This layout cannot be drawn.")
      return <real.ThreeColumns {...props} />
    },
  }
})

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal("ResizeObserver", Observer)
  vi.stubGlobal("IntersectionObserver", Observer)
  vi.stubGlobal("matchMedia", (media: string) => ({
    matches: false,
    media,
    addEventListener() {},
    removeEventListener() {},
  }))
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  vi.spyOn(console, "error").mockImplementation(() => {})
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host, { onCaughtError: () => {} })
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  broken.tray = false
  broken.layout = false
  broken.text = true
  localStorage.clear()
})

const said = (id: string, text: string): TurnMessage => ({
  id,
  role: "user",
  at: 0,
  parts: [{ kind: "text", text }],
})

async function open(layout: string) {
  localStorage.setItem("nessa.desktop.workspace-layout", layout)
  const source = fakeSource()
  source.transcripts.set("a", {
    ...emptyTranscript("a"),
    revision: 2,
    messages: [said("m", "hello BOOM"), said("n", "a healthy neighbour")],
  })
  const store = testStore(source)
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await act(async () =>
    root.render(
      <RootBoundary>
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
          </ClockProvider>
        </Provider>
      </RootBoundary>,
    ),
  )
}

const eventually = (check: () => void) =>
  vi.waitFor(
    async () => {
      await act(settle)
      check()
    },
    { timeout: 10_000, interval: 50 },
  )
const shown = (selector: string) => host.querySelector(selector)
const layouts = ["columns", "sidebar", "issues"]

it.each(layouts)(
  "[SAFETYNET-001|test|one-bad-message] %s keeps the chat around a message it cannot draw",
  async (layout) => {
    await open(layout)
    await eventually(() =>
      expect(shown("[data-not-shown]")?.textContent).toContain(
        "Couldn’t show this message",
      ),
    )
    expect(host.textContent).toContain("a healthy neighbour")
    expect(shown("[data-surface-load]")).toBeNull()
    broken.text = false
    await act(async () =>
      shown("[data-not-shown] button")?.dispatchEvent(
        new MouseEvent("click", { bubbles: true }),
      ),
    )
    expect(shown("[data-not-shown]")).toBeNull()
    expect(host.textContent).toContain("hello BOOM")
  },
  20_000,
)

it.each(layouts)(
  "[SAFETYNET-002|test|one-bad-chat] %s keeps the window around a chat it cannot draw",
  async (layout) => {
    broken.tray = true
    await open(layout)
    await eventually(() =>
      expect(shown('[data-surface-load="crashed"]')?.textContent).toContain("Try again"),
    )
    expect(shown('[data-surface-load="crashed"]')?.closest("article")).not.toBeNull()
    expect(host.textContent).not.toContain("can’t start")
  },
  20_000,
)

it("[SAFETYNET-002|test|one-bad-layout] the window stays when a layout cannot be drawn", async () => {
  broken.layout = true
  await open("columns")
  await eventually(() =>
    expect(shown('[data-surface-load="crashed"]')?.textContent).toContain("Try again"),
  )
  expect(host.textContent).not.toContain("can’t start")
}, 20_000)
