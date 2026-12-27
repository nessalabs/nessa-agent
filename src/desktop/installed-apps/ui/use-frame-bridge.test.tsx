// @vitest-environment jsdom
import { guardFrameFocus } from "../../widgets/app/adapters/dom/frame-focus"
import { act, StrictMode, useContext, useEffect } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { InstalledPlugin } from "@nessa/client/internal"
import type { AppViewPlace } from "../../workspace/model/app-view"
import type { FrameBridge } from "../adapters/frame-bridge-driver"
import type { InstalledAppsGateway } from "../adapters/installed-apps-gateway"
import { pickedCommands } from "../adapters/picked-commands"
import { wholeAppView } from "../model/app-views"
import { InstalledAppsContext, InstalledAppsProvider } from "./installed-apps-context"
import { KeepsPicks } from "./keeps-picks"
import { useFrameBridge } from "./use-frame-bridge"

const page = { appId: "notes", view: "main" }
const picked = {
  id: "side-chat",
  reference: { kind: "session" as const, sessionId: "c1" },
}
const notes = (commands: InstalledPlugin["commands"]): InstalledPlugin => ({
  pluginId: "notes",
  packageVersion: "1.0.0",
  digest: "0".repeat(64),
  views: [wholeAppView],
  commands,
})
const declares = [
  { id: "side-chat", title: "Side chat", on: ["session" as const], view: "main" },
]

let host: HTMLDivElement
let root: Root
let commands: ReturnType<typeof pickedCommands>
let bridges: Partial<Record<AppViewPlace, FrameBridge>>

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  commands = pickedCommands()
  bridges = {}
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

function Page({ place }: { place: AppViewPlace }) {
  const bridge = useFrameBridge(page.appId, page.view, place)
  useEffect(() => {
    if (bridge) bridges[place] = bridge
  }, [bridge, place])
  return null
}

async function show(places: readonly AppViewPlace[], app = notes(declares)) {
  await act(async () =>
    root.render(
      <StrictMode>
        <InstalledAppsContext.Provider
          value={{
            ...defaults,
            pickedCommands: commands,
            listing: { kind: "ready", apps: [app] },
          }}
        >
          {places.map((place) => (
            <Page key={place} place={place} />
          ))}
        </InstalledAppsContext.Provider>
      </StrictMode>,
    ),
  )
}

const defaults = (() => {
  let value: Parameters<typeof InstalledAppsContext.Provider>[0]["value"] | undefined
  function Read() {
    value = useContext(InstalledAppsContext)
    return null
  }
  const at = document.createElement("div")
  const reader = createRoot(at)
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  act(() => reader.render(<Read />))
  act(() => reader.unmount())
  if (!value) throw new Error("the context has a default")
  return value
})()

function heard(place: AppViewPlace): readonly string[] {
  const posted: string[] = []
  bridges[place]?.opened((message) => posted.push((message as { method: string }).method))
  bridges[place]?.listening()
  return posted
}

it("[PLUGCMD-003|unit|only-the-pane-is-told] tells the page in the pane, not the same page in the sidebar", async () => {
  commands.pick(page, picked)
  await show(["sidebar", "pane"])
  expect(heard("sidebar")).toEqual(["nessa/app-context"])
  expect(heard("pane")).toEqual(["nessa/app-context", "nessa/command"])
})

it("[PLUGCMD-003|unit|removed-command-is-not-told] tells nothing of a command an update took away", async () => {
  await show(["pane"])
  commands.pick(page, picked)
  await show(["pane"], notes([]))
  expect(heard("pane")).toEqual(["nessa/app-context"])
  expect(commands.openPass(page)).toBeUndefined()
})

it("[PLUGCMD-003|unit|closed-page-drops-its-pick] drops a pick whose pane closed before the page was loaded", async () => {
  const shown = (open: boolean) =>
    act(async () =>
      root.render(
        <InstalledAppsContext.Provider value={{ ...defaults, pickedCommands: commands }}>
          {open ? <KeepsPicks {...page}>loading</KeepsPicks> : null}
        </InstalledAppsContext.Provider>,
      ),
    )
  commands.pick(page, picked)
  await shown(true)
  await shown(false)
  expect(commands.take(page)).toBeUndefined()
})

it("forgets what was picked when the window goes to another gateway", async () => {
  const held: ReturnType<typeof pickedCommands>[] = []
  function Read() {
    held.push(useContext(InstalledAppsContext).pickedCommands)
    return null
  }
  const gateway = () =>
    ({ installed: async () => [notes(declares)] }) as unknown as InstalledAppsGateway
  const first = gateway()
  const shown = (from: InstalledAppsGateway) =>
    act(async () =>
      root.render(
        <InstalledAppsProvider gateway={from} installable={false}>
          <Read />
        </InstalledAppsProvider>,
      ),
    )
  await shown(first)
  held.at(-1)?.pick(page, picked)
  await shown(first)
  expect(held.at(-1)).toBe(held[0])
  await shown(gateway())
  expect(held.at(-1)?.take(page)).toBeUndefined()
})

it("[APPREF-004|test|acting-elsewhere-ends-it] ends what a pick lets a page open when the person presses or types, not while its key is held", async () => {
  const held: ReturnType<typeof pickedCommands>[] = []
  function Read() {
    held.push(useContext(InstalledAppsContext).pickedCommands)
    return null
  }
  await act(async () =>
    root.render(
      <InstalledAppsProvider gateway={undefined} installable={false}>
        <Read />
      </InstalledAppsProvider>,
    ),
  )
  const picks = held.at(-1)
  const mayStillOpen = (act: () => void) => {
    picks?.pick(page, picked)
    picks?.take(page)
    act()
    return picks?.openPass(page) !== undefined
  }
  const mayOpenAfter = (event: Event) => mayStillOpen(() => window.dispatchEvent(event))
  expect(mayOpenAfter(new KeyboardEvent("keydown", { repeat: true }))).toBe(true)
  expect(mayOpenAfter(new KeyboardEvent("keydown"))).toBe(false)
  expect(mayOpenAfter(new Event("pointerdown"))).toBe(false)

  const field = document.createElement("input")
  const plain = document.createElement("iframe")
  const guardedPage = document.createElement("iframe")
  document.body.append(field, plain, guardedPage)
  const guard = guardFrameFocus(guardedPage, {
    held: () => {},
    returned: () => {},
    keepsTaking: () => {},
  })
  const goInto = (element: HTMLElement) => {
    element.focus()
    window.dispatchEvent(new Event("blur"))
    field.focus()
    window.dispatchEvent(new Event("focus"))
  }
  expect(mayStillOpen(() => goInto(field))).toBe(true)
  expect(mayStillOpen(() => goInto(guardedPage))).toBe(true)
  expect(mayStillOpen(() => goInto(plain))).toBe(false)
  expect(mayStillOpen(() => guard.pressed())).toBe(false)
  guard.end()
  for (const each of [field, plain, guardedPage]) each.remove()
})

it("[COMPANION-007|test|page-told-its-chat] tells a page shown large which chat it stands beside", async () => {
  function Beside({ at }: { at: string }) {
    const bridge = useFrameBridge(page.appId, page.view, "focus", {
      at,
      sessionId: "chat-1",
    })
    useEffect(() => {
      if (bridge) bridges.focus = bridge
    }, [bridge])
    return null
  }
  const shows = (at: string) =>
    act(async () =>
      root.render(
        <InstalledAppsContext.Provider value={defaults}>
          <Beside at={at} />
        </InstalledAppsContext.Provider>,
      ),
    )
  await shows("udid-1")
  const posted: unknown[] = []
  bridges.focus?.opened((message) => posted.push(message))
  bridges.focus?.listening()
  await shows("udid-2")
  expect(posted).toEqual(
    ["udid-1", "udid-2"].map((at) => ({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params: { view: page.view, place: "focus", at, sessionId: "chat-1" },
    })),
  )
})
