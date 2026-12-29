// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import {
  desktopEventBus,
  type DesktopEventMap,
  type DesktopEventName,
} from "../../adapters/desktop-event-bus"
import type { WorkspaceLayoutId } from "../../model/workspace-layout"
import { tabsOf } from "../../issues/adapters/store/places-slice"
import { loadWorkspace, showContent } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testStore } from "../../workspace/testing"
import { windowActs } from "./window-acts"

const heard: [DesktopEventName, unknown][] = []
let stops: (() => void)[] = []

beforeEach(() => {
  heard.length = 0
  const follow = <K extends DesktopEventName>(name: K) =>
    desktopEventBus.on(
      name,
      ((payload?: DesktopEventMap[K]) => void heard.push([name, payload])) as never,
    )
  stops = [
    follow("show-workspace"),
    follow("open-settings"),
    desktopEventBus.on("open-settings", (opening) =>
      opening?.onAbout?.(opening.about === "theme"),
    ),
    follow("open-library"),
    follow("open-place"),
  ]
})

afterEach(() => {
  for (const stop of stops) stop()
  localStorage.clear()
})

async function window(layout: WorkspaceLayoutId) {
  localStorage.setItem("nessa.desktop.workspace-layout", layout)
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(showContent({ content: "agents" }))
  const front = () => {
    const { places } = store.getState().issues
    if (places.shown.kind !== "project") return null
    const { tabs, front } = tabsOf(places, places.shown.project)
    return tabs.find((tab) => tab.id === front) ?? null
  }
  return { store, front, acts: windowActs(store) }
}

describe("[VOICECALL-004|test|a-tab-in-front] a tab the voice opens", () => {
  it("is a new one, in front, at the address, the search or nothing", async () => {
    const { store, front, acts } = await window("issues")
    for (const [asked, url] of [
      ["github.com", "https://github.com/"],
      ["weather in Oslo", "https://www.google.com/search?q=weather%20in%20Oslo"],
      ["", ""],
    ]) {
      expect(acts.openBrowserTab(asked)).toBe("opened")
      expect(front()).toMatchObject({ kind: "browser", url })
      expect(store.getState().workspace.content).toBe("panes")
    }
    expect(heard.map(([name]) => name)).toEqual(Array(3).fill("show-workspace"))
  })

  it("never opens what is not a web page, and leaves the window as it was", async () => {
    const { store, acts } = await window("issues")
    const before = store.getState()
    for (const address of ["file:///etc/hosts", "javascript:alert(1)"])
      expect(acts.openBrowserTab(address)).toBe("not_an_address")
    expect(store.getState()).toBe(before)
    expect(heard).toEqual([])
  })

  it("opens in the panel where the window has no tabs", async () => {
    const { store, acts } = await window("columns")
    expect(acts.openBrowserTab("github.com")).toBe("opened")
    expect(Object.values(store.getState().workspace.pageStarts)).toMatchObject([
      { url: "https://github.com/" },
    ])
  })
})

describe("[VOICECALL-005|test|places] a page the voice shows", () => {
  it("is the one named", async () => {
    const { store, acts } = await window("issues")
    expect(await acts.openPlace("projects", "")).toBe("opened")
    expect(store.getState().issues.places.shown).toEqual({ kind: "projects" })
    expect(await acts.openPlace("tasks", "")).toBe("opened")
    expect(store.getState().issues.places.shown).toEqual({ kind: "all" })
    heard.length = 0
    expect(await acts.openPlace("library", "")).toBe("opened")
    expect(await acts.openPlace("devices", "")).toBe("opened")
    expect(await acts.openPlace("settings", "")).toBe("opened")
    expect(await acts.openPlace("settings", "theme")).toBe("opened")
    expect(await acts.openPlace("settings", "no such thing")).toBe("nothing_found")
    expect(heard).toEqual([
      ["show-workspace", undefined],
      ["open-library", {}],
      ["show-workspace", undefined],
      ["open-place", "devices"],
      ["open-settings", { tab: undefined, environment: undefined }],
      ["open-settings", { about: "theme", onAbout: expect.any(Function) }],
      ["open-settings", { about: "no such thing", onAbout: expect.any(Function) }],
    ])
  })

  it("is said not to be there in a layout without it", async () => {
    const { store, acts } = await window("columns")
    const before = store.getState()
    expect(await acts.openPlace("tasks", "")).toBe("not_available")
    expect(store.getState()).toBe(before)
  })
})
