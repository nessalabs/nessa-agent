// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { InstalledPlugin } from "@nessa/client/internal"
import { isMac } from "../../adapters/platform"
import { chordEvent, chordLabel, type Chord } from "../../model/keyboard"
import { chooseForCommand } from "../adapters/command-choices"
import shippedShortcuts from "../../../../protocol/defaults/shortcuts.v1.json"
import { AppCommands } from "./app-commands"
import { InstalledAppsContext } from "./installed-apps-context"
import { pickedCommands } from "../adapters/picked-commands"
import { unownedAppChanges } from "./use-app-changes-owner"

const appId = "lab-notes"
const ids = ["one", "two", "three", "four"]
const app = {
  pluginId: appId,
  views: [{ id: "main", places: ["pane"], opens: "here" }],
  commands: ids.map((id) => ({ id, title: `Do ${id}`, on: ["session"], view: "main" })),
} as unknown as InstalledPlugin

const y: Chord = { code: "KeyY", command: true, shift: true }
const label = chordLabel(y, isMac)

vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  loadShortcuts: async () => shippedShortcuts,
}))

let host: HTMLDivElement
let root: Root

const context = {
  gateway: undefined,
  outsideKeys: undefined,
  sandbox: undefined,
  appSessions: undefined,
  pickedCommands: pickedCommands(),
  installable: true,
  requestId: () => "r",
  listing: { kind: "ready", apps: [app] },
  mountedApps: [],
  refresh: () => {},
  markChanged: () => {},
  setMounted: async () => undefined,
  setUp: async () => false,
  update: async () => false,
  showSheetIn: () => {},
  changes: unownedAppChanges,
} as const

beforeEach(async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  await act(async () =>
    root.render(
      <InstalledAppsContext.Provider value={context}>
        <AppCommands appId={appId} heading={(count) => <h3>{count}</h3>} />
      </InstalledAppsContext.Provider>,
    ),
  )
})

afterEach(async () => {
  await act(async () => {
    for (const command of ids)
      chooseForCommand({ appId, command }, { button: false, shortcut: undefined })
    root.unmount()
  })
  host.remove()
})

function found(selector: string): HTMLElement {
  const element = host.querySelector<HTMLElement>(selector)
  if (!element) throw new Error(`no ${selector}`)
  return element
}
const toggle = (id: string) => found(`[data-command-button="${id}"] [role=switch]`)
const row = (id: string) => found(`[data-command-shortcut="${id}"]`)
const ask = (id: string) =>
  found(`[data-command-shortcut="${id}"] [data-command-shortcut-action]`)
const click = (element: HTMLElement) => act(async () => element.click())
async function press(init: KeyboardEventInit) {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init })
  await act(async () => {
    ;(document.activeElement ?? document.body).dispatchEvent(event)
  })
}
const chord = (keys: Chord) => press({ key: "y", ...chordEvent(keys, isMac) })

it("[PLUGCMD-005|unit|three-buttons-at-most] offers no fourth button until one is turned off", async () => {
  for (const id of ["one", "two", "three"]) await click(toggle(id))
  expect(toggle("three").getAttribute("aria-checked")).toBe("true")
  expect(toggle("four").hasAttribute("disabled")).toBe(true)
  await click(toggle("one"))
  expect(toggle("four").hasAttribute("disabled")).toBe(false)
})

it("[PLUGCMD-005|unit|fourth-choice-waits] lets a chosen button without room be turned off", async () => {
  await act(async () => {
    for (const command of ids) chooseForCommand({ appId, command }, { button: true })
  })
  const four = toggle("four")
  expect(four.getAttribute("aria-checked")).toBe("true")
  expect(found('[data-command-button="four"]').textContent).toContain(
    "3 commands are shown already",
  )
  await click(four)
  expect(four.getAttribute("aria-checked")).toBe("false")
  expect(four.hasAttribute("disabled")).toBe(true)
})

it("[PLUGCMD-006|unit|later-holder-wins] names who holds a shortcut that no longer works", async () => {
  await act(async () => {
    for (const command of ["two", "one"])
      chooseForCommand({ appId, command }, { shortcut: y })
  })
  expect(row("two").textContent).toContain("Does nothing: used by Lab notes: Do one")
})

it.each<[string, Chord]>([
  ["Nessa Panel", { code: "KeyD", command: true, shift: true }],
  ["Redo", { code: "KeyZ", command: true, shift: true }],
  ["Close tab", { code: "KeyW", command: true, shift: true }],
  ["Show every agent", { code: "KeyA", command: true, shift: true }],
])(
  "[PLUGCMD-006|unit|held-key-names-its-holder] knows the key of %s",
  async (holder, keys) => {
    await click(ask("one"))
    await chord(keys)
    expect(row("one").querySelector("[role=alert]")?.textContent).toContain(holder)
  },
)

it("[PLUGCMD-006|unit|shortcut-assigned] keeps the keys pressed and says them", async () => {
  await click(ask("one"))
  expect(document.activeElement).toBe(ask("one"))
  await press({ key: "Shift", code: "ShiftLeft", shiftKey: true })
  expect(ask("one").textContent).toBe("Press the keys…")
  await chord(y)
  expect(row("one").querySelector("kbd")?.textContent).toBe(label)
  expect(ask("one").textContent).toBe("Remove")
})

it("[PLUGCMD-006|unit|shortcut-removed] forgets it", async () => {
  await click(ask("one"))
  await chord(y)
  await click(ask("one"))
  expect(row("one").querySelector("kbd")).toBeNull()
  expect(ask("one").textContent).toBe("Add")
})

it("[PLUGCMD-006|unit|other-keys-refused] says what is taken and keeps asking", async () => {
  await click(ask("one"))
  await press({ key: "y", code: "KeyY" })
  expect(row("one").querySelector("[role=alert]")?.textContent).toBe(
    "Y can’t be a shortcut here",
  )
  await chord(y)
  expect(row("one").querySelector("[role=alert]")).toBeNull()
  expect(row("one").querySelector("kbd")?.textContent).toBe(label)
})

it("[PLUGCMD-006|unit|held-key-names-its-holder] refuses a key another command or Nessa holds", async () => {
  await click(ask("one"))
  await chord(y)
  await click(ask("two"))
  await chord(y)
  expect(row("two").querySelector("[role=alert]")?.textContent).toBe(
    `${label} is taken by Lab notes: Do one`,
  )
  expect(row("two").querySelector("kbd")).toBeNull()
  await click(ask("two"))
  await chord({ code: "KeyA", command: true, shift: true })
  expect(row("two").querySelector("[role=alert]")?.textContent).toContain(
    "is taken by Show every agent at a glance",
  )
})

it("[PLUGCMD-006|unit|escape-stops-asking] stops asking and lets nothing else hear Escape", async () => {
  const heard = vi.fn()
  host.addEventListener("keydown", heard)
  await click(ask("one"))
  await press({ key: "Escape", code: "Escape" })
  expect(heard).not.toHaveBeenCalled()
  expect(ask("one").textContent).toBe("Add")
})

it("[PLUGCMD-006|unit|escape-stops-asking] stops asking when the focus leaves", async () => {
  await click(ask("one"))
  await act(async () => toggle("two").focus())
  expect(ask("one").textContent).toBe("Add")
})
