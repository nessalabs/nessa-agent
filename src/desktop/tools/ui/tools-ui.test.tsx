// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AgentView } from "../../../conversation"
import { sampleTools } from "../adapters/sample-tools"
import type { ToolsSource } from "../application/ports"
import { toolChoices } from "../application/tool-choices"
import { ProjectToolsPage } from "./project-tools-page"
import { ToolsAskCard } from "./tools-ask-card"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const names = ["services", "database"] as const
const ask = { names: [...names], why: "It has a web server." }
const view: AgentView & { tools: typeof ask } = {
  viewId: "one",
  version: "1.0",
  state: "open",
  kind: "tools",
  tools: ask,
  fallback: "",
}
const suggested = () =>
  sampleTools({ shop: { viewId: "one", state: "open", tools: [...names] } })
const inShop = (source: ToolsSource) =>
  toolChoices(source, () => () => {}).at("local", "shop")
const named = (name: string) =>
  [...place.querySelectorAll("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
  )
const press = (name: string) => act(async () => named(name)?.click())

async function card(source: ToolsSource, viewId = "one") {
  const added = vi.fn()
  await act(async () =>
    root.render(
      <ToolsAskCard
        view={{ ...view, viewId }}
        at={inShop(source)}
        disabled={false}
        onAdding={() => added}
      />,
    ),
  )
  return added
}

it("[PROJTOOLS-006|test|adds-what-was-picked] adds what stays on, and opens it", async () => {
  const source = suggested()
  const added = await card(source)
  await press("Services")
  await press("Add 1")
  expect(place.textContent).toContain("Database added")
  expect(added).toHaveBeenCalledExactlyOnceWith("database")
  const { effective } = await source.read({ gatewayId: "local", projectId: "shop" })
  expect(effective).toMatchObject({ services: "helps", database: "always" })
})

it("can't add nothing", async () => {
  await card(suggested())
  await press("Services")
  await press("Database")
  expect(named("Add")?.hasAttribute("disabled")).toBe(true)
})

it("[PROJTOOLS-006|test|not-now] settles on Not now and opens nothing", async () => {
  const added = await card(suggested())
  await press("Not now")
  expect(place.querySelector("button")).toBeNull()
  expect(place.textContent).toContain("Not now")
  expect(added).not.toHaveBeenCalled()
})

it("[PROJTOOLS-006|test|answered-once] only says why on a card that isn't the one on record", async () => {
  await card(suggested(), "two")
  expect(place.querySelector("button")).toBeNull()
  expect(place.textContent).toContain(ask.why)
})

it("[PROJTOOLS-006|test|all-or-nothing] says so when the answer wasn't kept, and can be pressed again", async () => {
  const source = suggested()
  const answer = vi.fn(source.answer).mockRejectedValueOnce(new Error("away"))
  const added = await card({ ...source, answer })
  await press("Add 2")
  expect(place.querySelector('[role="alert"]')?.textContent).toContain("Couldn’t save")
  expect(added).not.toHaveBeenCalled()
  await press("Add 2")
  expect(place.textContent).toContain("Services and Database added")
})

const shownWays = () =>
  [...place.querySelectorAll("[data-tool]")].map(
    (row) => row.querySelector("[data-choice-trigger]")?.textContent,
  )

async function choose(tool: string, label: string) {
  const trigger = place.querySelector<HTMLElement>(
    `[data-tool="${tool}"] [data-choice-trigger]`,
  )
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const item = [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find(
    (each) => each.textContent === label,
  )
  expect(item).toBeDefined()
  await act(async () => item?.click())
}

it("[PROJTOOLS-008|test|a-project-page] has Same as Settings first, and shows a choice at once", async () => {
  const source = sampleTools()
  await act(async () =>
    root.render(<ProjectToolsPage onSettings={() => {}} at={inShop(source)} />),
  )
  expect(shownWays()).toEqual(Array(4).fill("Same as Settings"))
  await choose("keys", "Off")
  expect(shownWays()).toEqual([
    "Same as Settings",
    "Off",
    "Same as Settings",
    "Same as Settings",
  ])
  await choose("keys", "Same as Settings")
  expect(shownWays()).toEqual(Array(4).fill("Same as Settings"))
})

it("[PROJTOOLS-008|test|could-not-be-kept] shows what is kept and says so", async () => {
  const source = sampleTools()
  const refuses = () => Promise.reject(new Error("away"))
  await act(async () =>
    root.render(
      <ProjectToolsPage
        onSettings={() => {}}
        at={inShop({ ...source, choose: refuses })}
      />,
    ),
  )
  await choose("keys", "Off")
  await vi.waitFor(() =>
    expect(place.querySelector('[role="alert"]')?.textContent).toMatch(/Couldn’t save/),
  )
  expect(shownWays()[1]).toBe("Same as Settings")
})

it("[PROJTOOLS-008|test|an-older-answer] says nothing of an older choice that failed when a later one was kept", async () => {
  const source = sampleTools()
  const fails: (() => void)[] = []
  const sometimes: ToolsSource["choose"] = (place, tool, way) =>
    way === "off"
      ? new Promise((_, reject) => fails.push(() => reject(new Error("away"))))
      : source.choose(place, tool, way)
  await act(async () =>
    root.render(
      <ProjectToolsPage
        onSettings={() => {}}
        at={inShop({ ...source, choose: sometimes })}
      />,
    ),
  )
  await choose("keys", "Off")
  await choose("keys", "Always")
  await act(async () => fails[0]?.())
  await vi.waitFor(() => expect(shownWays()[1]).toBe("Always"))
  expect(place.querySelector('[role="alert"]')).toBeNull()
})

it("[PROJTOOLS-003|test|a-project-of-someone-else] offers no choice in a project that isn't theirs", async () => {
  const source = sampleTools()
  const read = () => source.read({ gatewayId: "local" })
  await act(async () =>
    root.render(
      <ProjectToolsPage onSettings={() => {}} at={inShop({ ...source, read })} />,
    ),
  )
  expect(place.querySelectorAll("[data-tool]")).toHaveLength(0)
  expect(place.textContent).toMatch(/^Only the person whose project/)
})

it("says when the choices can't be read, and reads them again", async () => {
  const source = sampleTools()
  const read = vi
    .fn(source.read)
    .mockRejectedValueOnce(new Error("away"))
    .mockRejectedValueOnce(new Error("away"))
  await act(async () =>
    root.render(
      <ProjectToolsPage onSettings={() => {}} at={inShop({ ...source, read })} />,
    ),
  )
  expect(place.textContent).toContain("couldn’t read which tools show here")
  await press("Try again")
  await press("Try again")
  expect(shownWays()).toHaveLength(4)
})
