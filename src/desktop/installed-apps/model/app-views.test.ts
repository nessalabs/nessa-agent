import { describe, expect, it } from "vitest"
import {
  asksForSidebar,
  paneViews,
  mayHaveSidebarRow,
  sidebarView,
  wholeAppView,
  type DeclaredView,
} from "./app-views"

const home: DeclaredView = {
  id: "home",
  title: "Semester",
  places: ["sidebar"],
  opens: "here",
}
const aside: DeclaredView = {
  id: "aside",
  title: "Side chat",
  places: ["pane"],
  opens: "beside",
}

describe("an app's views", () => {
  it("[APPPANE-001|unit|views-listed] draws the view that asked for the sidebar, else the first", () => {
    expect(asksForSidebar([aside, home])).toBe(true)
    expect(asksForSidebar([aside])).toBe(false)
    expect(sidebarView({ pluginId: "notes", views: [aside, home] })).toBe(home)
    expect(sidebarView({ pluginId: "notes", views: [aside] })).toBe(aside)
    expect(sidebarView({ pluginId: "notes", views: [] })).toBeUndefined()
  })

  it("[COMPANION-005|test|focus-is-not-a-pane] never offers a view that only stands beside a chat", () => {
    const phone: DeclaredView = { id: "phone", places: ["focus"], opens: "here" }
    const only = { pluginId: "phones", views: [phone] }
    const both = { pluginId: "phones", views: [phone, aside] }
    expect(sidebarView(only)).toBeUndefined()
    expect(sidebarView(both)).toBe(aside)
    expect([only, both, { ...only, views: [] }].map(mayHaveSidebarRow)).toEqual([
      false,
      true,
      true,
    ])
    expect(paneViews([only])).toEqual([])
    expect(paneViews([both]).map(({ view }) => view)).toEqual(["aside"])
    expect(asksForSidebar([phone])).toBe(false)
  })

  it("[APPPANE-002|unit|view-in-switcher] offers only what a pane can show, named by the app when untitled", () => {
    expect(
      paneViews([
        { pluginId: "notes", views: [home, aside] },
        { pluginId: "lab-notes", views: [wholeAppView] },
        { pluginId: "runs-a-program", views: [] },
      ]),
    ).toEqual([
      {
        appId: "notes",
        view: "aside",
        title: "Side chat",
        appName: "Notes",
        opens: "beside",
      },
      {
        appId: "lab-notes",
        view: "main",
        title: "Lab notes",
        appName: "Lab notes",
        opens: "here",
      },
    ])
  })
})
