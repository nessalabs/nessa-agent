import { describe, expect, it } from "vitest"
import {
  firstTabOf,
  namesItsTab,
  searchSettings,
  setting,
  settingsCategories,
  settingsCategory,
  settingsEntries,
  settingsTab,
  showsTabs,
  tabsOf,
} from "./settings-catalogue"

describe("the settings catalogue", () => {
  it("gives every tab an id no other tab has, so a tab names its category", () => {
    const ids = settingsCategories.flatMap((category) =>
      category.tabs.map((tab) => tab.id),
    )
    expect(new Set(ids).size).toBe(ids.length)
  })

  it("gives every category and setting a unique id", () => {
    const categories = settingsCategories.map((category) => category.id)
    expect(new Set(categories).size).toBe(categories.length)
    const settings = settingsEntries.map((entry) => entry.id)
    expect(new Set(settings).size).toBe(settings.length)
  })

  it("keeps the sidebar short", () => {
    expect(settingsCategories.length).toBeLessThanOrEqual(9)
    expect(
      settingsCategories.filter((category) => !("feature" in category)).length,
    ).toBeLessThanOrEqual(8)
  })

  it("puts every tab under the category that lists it", () => {
    for (const category of settingsCategories) {
      expect(tabsOf(category.id).map((tab) => tab.id)).toEqual(
        category.tabs.map((tab) => tab.id),
      )
      for (const tab of category.tabs)
        expect(settingsTab(tab.id).category).toBe(category.id)
    }
  })

  it("opens a category on its first tab", () => {
    expect(firstTabOf("appearance")).toBe("theme")
    expect(firstTabOf("about")).toBe("about")
  })

  it("reads a setting's own name and description", () => {
    expect(setting("tint-from-picture")).toMatchObject({
      tab: "header",
      label: "Tint app from header picture",
    })
  })

  it("keeps the mode and experiments under Advanced, just before About", () => {
    const ids = settingsCategories.map((category) => category.id)
    expect(ids.slice(-2)).toEqual(["advanced", "about"])
    expect(tabsOf("advanced").map((tab) => tab.id)).toEqual([
      "mode",
      "experimental",
      "setup",
    ])
    expect(settingsTab("experimental")).toMatchObject({
      category: "advanced",
      label: "Experimental",
    })
    expect(
      settingsEntries
        .filter((entry) => settingsTab(entry.tab).category === "advanced")
        .map((entry) => entry.id),
    ).toEqual(["advanced-mode", "subagents-preview", "replay-onboarding"])
    expect(setting("replay-onboarding")).toMatchObject({
      tab: "setup",
      label: "Replay onboarding",
    })
    expect(setting("subagents-preview").label).toBe("Subagents")
  })

  it("shows a category's tabs only when it has several to choose from", () => {
    expect(showsTabs("appearance")).toBe(true)
    expect(showsTabs("advanced")).toBe(true)
    expect(showsTabs("about")).toBe(false)
  })

  it("leaves a gated tab out of the strip and out of search while its gate is closed", () => {
    const closed = () => false
    expect(tabsOf("teams").map((tab) => tab.id)).toEqual(["teams", "usage"])
    expect(tabsOf("teams", closed).map((tab) => tab.id)).toEqual(["teams"])
    expect(showsTabs("teams", closed)).toBe(false)
    const labels = (open?: () => boolean) =>
      searchSettings("usage", () => true, open).map((match) => match.label)
    expect(labels()).toContain("Usage & limits")
    expect(labels(closed)).not.toContain("Usage & limits")
  })

  it("never names a tab in the strip as its category is named, so no word shows twice at once", () => {
    for (const category of settingsCategories)
      if (showsTabs(category.id))
        for (const tab of tabsOf(category.id))
          expect(tab.label, category.id).not.toBe(category.label)
  })

  it("lists only what is built: no page of controls that would do nothing", () => {
    expect(settingsCategories.map((category) => category.id)).toEqual([
      "appearance",
      "workspace",
      "chat",
      "terminal",
      "connections",
      "teams",
      "privacy",
      "advanced",
      "about",
    ])
    expect(tabsOf("chat").map((tab) => tab.id)).toEqual(["decisions"])
    expect(tabsOf("terminal").map((tab) => tab.id)).toEqual(["terminal-resume"])
    expect(tabsOf("connections").map((tab) => tab.id)).toEqual([
      "integrations",
      "accounts",
      "devices",
      "gateways",
    ])
    expect(tabsOf("teams").map((tab) => tab.id)).toEqual(["teams", "usage"])
    expect(tabsOf("privacy").map((tab) => tab.id)).toEqual(["access", "native-hooks"])
    for (const category of settingsCategories) expect("dek" in category).toBe(false)
  })

  it("finds auto-pick under Chat settings › Decisions", () => {
    expect(searchSettings("auto-pick")[0]).toMatchObject({
      category: "chat",
      tab: "decisions",
      setting: "auto-pick",
      trail: "Chat settings",
    })
    expect(searchSettings("pick after")[0]).toMatchObject({ setting: "auto-pick-after" })
    expect(searchSettings("terminal")[0]).toMatchObject({ category: "terminal" })
    const hidden = searchSettings("terminal resume", (id) => id !== "terminal")
    expect(hidden.some((match) => match.category === "terminal")).toBe(false)
  })

  it("knows a setting named like its tab, whose group needs no title on screen", () => {
    expect(namesItsTab("workspace-layout")).toBe(true)
    expect(namesItsTab("mcp-servers")).toBe(true)
    expect(namesItsTab("icon-family")).toBe(false)
    expect(namesItsTab("github")).toBe(false)
  })

  it("keeps Access first and routes hook settings to their own privacy tab", () => {
    expect(firstTabOf("privacy")).toBe("access")
    expect(settingsTab("native-hooks")).toMatchObject({
      category: "privacy",
      label: "Native hooks",
    })
    for (const id of ["claude-native-hooks", "codex-native-hooks"] as const) {
      const entry = setting(id)
      expect(entry.tab).toBe("native-hooks")
      expect(searchSettings(entry.label)[0]).toMatchObject({
        category: "privacy",
        tab: "native-hooks",
        setting: id,
        trail: "Privacy & Permissions › Native hooks",
      })
    }
  })

  it("names every category by its label", () => {
    expect(settingsCategory("privacy").label).toBe("Privacy & Permissions")
  })
})

describe("searchSettings", () => {
  it("finds nothing for an empty or blank query", () => {
    expect(searchSettings("")).toEqual([])
    expect(searchSettings("   ")).toEqual([])
  })

  it("jumps to the tab that holds a setting", () => {
    const [first] = searchSettings("tint")
    expect(first).toEqual({
      category: "appearance",
      tab: "header",
      setting: "tint-from-picture",
      label: "Tint app from header picture",
      trail: "Appearance › Header",
    })
  })

  it("finds a tab by its label", () => {
    expect(searchSettings("keyboard")[0]).toEqual({
      category: "workspace",
      tab: "keyboard",
      label: "Keyboard",
      trail: "Workspace",
    })
  })

  it("finds a category by its label, on its first tab", () => {
    expect(searchSettings("connections")[0]).toMatchObject({
      category: "connections",
      tab: "integrations",
      label: "Connections",
    })
  })

  it("finds a setting through its keywords", () => {
    expect(searchSettings("lucide").map((match) => match.setting)).toEqual([
      "icon-family",
    ])
    expect(
      searchSettings("fingerprint").some((match) => match.setting === "linked-devices"),
    ).toBe(true)
  })

  it("ignores case and needs every word somewhere", () => {
    expect(searchSettings("SESSION LIST")[0]?.setting).toBe("show-session-list")
    expect(searchSettings("session zebra")).toEqual([])
  })

  it("ranks a label that starts with the query above one that only contains it", () => {
    const labels = searchSettings("session").map((match) => match.label)
    expect(labels.indexOf("Sessions")).toBeLessThan(labels.indexOf("Show session list"))
  })

  it("does not return every setting in a category for the category's name", () => {
    const matches = searchSettings("appearance")
    expect(matches).toHaveLength(1)
    expect(matches[0]?.setting).toBeUndefined()
  })

  it("does not repeat a category whose first tab shares its name", () => {
    expect(searchSettings("about").filter((m) => m.label === "About")).toHaveLength(1)
  })

  it("names a single-tab category alone in the trail", () => {
    expect(searchSettings("version")[0]).toMatchObject({ tab: "about", trail: "About" })
  })

  it("finds Advanced, its Mode, and Experimental by their names and by what people call them", () => {
    expect(searchSettings("advanced")[0]).toEqual({
      category: "advanced",
      tab: "mode",
      label: "Advanced",
      trail: "",
    })
    for (const query of ["simple", "advanced mode"])
      expect(
        searchSettings(query).find((match) => match.setting === "advanced-mode"),
        query,
      ).toMatchObject({ category: "advanced", tab: "mode", trail: "Advanced › Mode" })
    for (const query of ["experimental", "labs", "preview"])
      expect(searchSettings(query)[0], query).toEqual({
        category: "advanced",
        tab: "experimental",
        label: "Experimental",
        trail: "Advanced",
      })
  })

  it("finds setup's replay by what people call it", () => {
    for (const query of ["onboarding", "replay", "welcome"])
      expect(
        searchSettings(query).find((match) => match.setting === "replay-onboarding"),
        query,
      ).toMatchObject({ category: "advanced", tab: "setup", trail: "Advanced › Setup" })
  })

  it("treats search syntax as plain text", () => {
    expect(() => searchSettings("(.*")).not.toThrow()
    expect(searchSettings("⌘-click")[0]?.setting).toBe("cmd-click-beside")
  })
})
