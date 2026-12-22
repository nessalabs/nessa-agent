import { describe, expect, it } from "vitest"
import {
  categoryGroup,
  firstTabOf,
  namesItsTab,
  scopeOfCategory,
  searchSettings,
  setting,
  settingsCategories,
  settingsCategory,
  settingsCategoryKind,
  settingsEntries,
  settingsKindLabel,
  settingsPageTitle,
  settingsScopes,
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

  it("organizes settings into three scopes: General, Agents, and Teams", () => {
    expect(settingsScopes.map((scope) => scope.id)).toEqual([
      "general",
      "agents",
      "teams",
    ])
    expect(
      settingsCategories
        .filter((category) => category.scope === "general")
        .map((category) => category.id),
    ).toEqual([
      "appearance",
      "workspace",
      "chat",
      "plugins",
      "terminal",
      "browser",
      "accounts",
      "security",
      "devices",
      "privacy",
      "advanced",
      "about",
    ])
    expect(
      settingsCategories
        .filter((category) => category.scope === "agents")
        .map((category) => category.id),
    ).toEqual(["agents", "integrations", "gateways", "webhooks"])
    expect(
      settingsCategories
        .filter((category) => category.scope === "teams")
        .map((category) => category.id),
    ).toEqual(["people", "teams", "enterprise", "usage"])
    expect(categoryGroup("accounts")).toBe("Account")
    expect(categoryGroup("security")).toBe("Account")
    expect(categoryGroup("devices")).toBe("Account")
    expect(categoryGroup("privacy")).toBe("Account")
    expect(categoryGroup("advanced")).toBe("App")
    expect(categoryGroup("about")).toBe("App")
    expect(categoryGroup("integrations")).toBe("Tools")
    expect(categoryGroup("usage")).toBe("Spend")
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
    expect(setting("vault-passphrase")).toMatchObject({
      tab: "security",
      label: "Vault passphrase",
    })
    expect(setting("reply-style")).toMatchObject({
      tab: "replies",
      label: "Reply style",
    })
  })

  it("keeps the mode and experiments under Advanced, just before About in General", () => {
    const generalIds = settingsCategories
      .filter((category) => category.scope === "general")
      .map((category) => category.id)
    expect(generalIds.slice(-2)).toEqual(["advanced", "about"])
    expect(tabsOf("advanced").map((tab) => tab.id)).toEqual([
      "mode",
      "experimental",
      "mock-agents",
      "outside-apps",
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

  it("stacks sections vertically on each page without horizontal tab strips", () => {
    for (const category of settingsCategories) {
      expect(showsTabs(category.id)).toBe(false)
    }
  })

  it("leaves a gated page or tab out of search while its gate is closed", () => {
    const closed = () => false
    const labels = (query: string, open?: () => boolean) =>
      searchSettings(query, () => true, open).map((match) => match.label)
    expect(labels("usage")).toContain("Usage & limits")
    expect(labels("usage", closed)).not.toContain("Usage & limits")
    expect(labels("mock agents")).toContain("Mock agents")
    expect(labels("mock agents", closed)).not.toContain("Mock agents")
  })

  it("finds auto-pick and replies under Chat", () => {
    expect(searchSettings("auto-pick")[0]).toMatchObject({
      scope: "general",
      category: "chat",
      tab: "decisions",
      setting: "auto-pick",
      trail: "Chat",
    })
    expect(searchSettings("pick after")[0]).toMatchObject({ setting: "auto-pick-after" })
    expect(searchSettings("reply style")[0]).toMatchObject({
      scope: "general",
      category: "chat",
      tab: "replies",
      setting: "reply-style",
    })
    expect(searchSettings("terminal")[0]).toMatchObject({ category: "terminal" })
    const hidden = searchSettings("terminal resume", (id) => id !== "terminal")
    expect(hidden.some((match) => match.category === "terminal")).toBe(false)
  })

  it("knows a setting named like its page, whose group needs no title on screen", () => {
    expect(namesItsTab("mcp-servers")).toBe(true)
    expect(namesItsTab("workspace-layout")).toBe(false)
    expect(namesItsTab("theme-colour")).toBe(false)
    expect(namesItsTab("icon-family")).toBe(false)
    expect(namesItsTab("github")).toBe(false)
  })

  it("maps every page back to its owning scope", () => {
    expect(scopeOfCategory("appearance")).toBe("general")
    expect(scopeOfCategory("security")).toBe("general")
    expect(scopeOfCategory("agents")).toBe("agents")
    expect(scopeOfCategory("integrations")).toBe("agents")
    expect(scopeOfCategory("teams")).toBe("teams")
    expect(scopeOfCategory("usage")).toBe("teams")
  })

  it("names every category by its label", () => {
    expect(settingsCategory("privacy").label).toBe("Privacy & Permissions")
  })

  it("[WORKSP-004|test|settings-device-vs-workspace-split] classifies every category as device or workspace and formats kind and page titles", () => {
    const deviceIds = settingsCategories
      .filter((category) => settingsCategoryKind(category.id) === "device")
      .map((category) => category.id)
    const workspaceIds = settingsCategories
      .filter((category) => settingsCategoryKind(category.id) === "workspace")
      .map((category) => category.id)

    expect(deviceIds).toEqual([
      "appearance",
      "workspace",
      "terminal",
      "browser",
      "security",
      "devices",
      "privacy",
      "advanced",
      "about",
    ])
    expect(workspaceIds).toEqual([
      "chat",
      "plugins",
      "accounts",
      "agents",
      "integrations",
      "gateways",
      "webhooks",
      "people",
      "teams",
      "enterprise",
      "usage",
    ])
    expect(settingsKindLabel("device", "Acme")).toBe("This device")
    expect(settingsKindLabel("workspace", "Acme")).toBe("Workspace · Acme")
    expect(settingsKindLabel("workspace", "")).toBe("Workspace")
    expect(settingsPageTitle("appearance", "Acme")).toBe("Appearance")
    expect(settingsPageTitle("people", "Acme")).toBe("People in Acme")
    expect(settingsPageTitle("teams", "Acme")).toBe("Teams in Acme")
    expect(settingsPageTitle("usage", "Acme")).toBe("Usage & limits in Acme")
    expect(settingsPageTitle("people", "This Mac")).toBe("People in This Mac")
  })
})

describe("searchSettings", () => {
  it("finds nothing for an empty or blank query", () => {
    expect(searchSettings("")).toEqual([])
    expect(searchSettings("   ")).toEqual([])
  })

  it("jumps to the page and scope that holds a setting", () => {
    const [first] = searchSettings("tint")
    expect(first).toEqual({
      scope: "general",
      category: "appearance",
      tab: "header",
      setting: "tint-from-picture",
      label: "Tint app from header picture",
      trail: "Appearance",
    })
  })

  it("finds a section by its label", () => {
    expect(searchSettings("keyboard")[0]).toEqual({
      scope: "general",
      category: "workspace",
      tab: "keyboard",
      label: "Keyboard",
      trail: "Workspace",
    })
  })

  it("finds pages across Agents and Teams scopes", () => {
    expect(searchSettings("mcp servers")[0]).toMatchObject({
      scope: "agents",
      category: "integrations",
      tab: "integrations",
      label: "MCP servers",
    })
    expect(searchSettings("usage")[0]).toMatchObject({
      scope: "teams",
      category: "usage",
      tab: "usage",
      label: "Usage & limits",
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

  it("names a single-section category alone in the trail", () => {
    expect(searchSettings("version")[0]).toMatchObject({ tab: "about", trail: "About" })
  })

  it("finds Advanced, its Mode, and Experimental by their names and by what people call them", () => {
    expect(searchSettings("advanced")[0]).toEqual({
      scope: "general",
      category: "advanced",
      tab: "mode",
      label: "Advanced",
      trail: "",
    })
    for (const query of ["simple", "advanced mode"])
      expect(
        searchSettings(query).find((match) => match.setting === "advanced-mode"),
        query,
      ).toMatchObject({
        scope: "general",
        category: "advanced",
        tab: "mode",
        trail: "Advanced",
      })
    for (const query of ["experimental", "labs", "preview"])
      expect(searchSettings(query)[0], query).toEqual({
        scope: "general",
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
      ).toMatchObject({
        scope: "general",
        category: "advanced",
        tab: "setup",
        trail: "Advanced",
      })
  })

  it("preserves single-section page keywords and descriptions without duplicating results", () => {
    for (const query of ["protocol", "model context", "mcp"]) {
      const hits = searchSettings(query).filter((m) => m.category === "integrations")
      expect(hits, query).toHaveLength(1)
      expect(hits[0]).toMatchObject({ scope: "agents", label: "MCP servers" })
    }
    for (const query of ["incoming", "encrypted"]) {
      const hits = searchSettings(query).filter((m) => m.category === "webhooks")
      expect(hits, query).toHaveLength(1)
      expect(hits[0]).toMatchObject({ scope: "agents", label: "Webhooks" })
    }
  })

  it("treats search syntax as plain text", () => {
    expect(() => searchSettings("(.*")).not.toThrow()
    expect(searchSettings("⌘-click")[0]?.setting).toBe("cmd-click-beside")
  })

  it("includes local-only settings such as Voice on This Mac and omits them on organization workspaces", () => {
    expect(
      searchSettings("voice", () => true, undefined, true).some(
        (match) => match.setting === "voice",
      ),
    ).toBe(true)
    expect(
      searchSettings("voice", () => true, undefined, false).some(
        (match) => match.setting === "voice",
      ),
    ).toBe(false)
    expect(searchSettings("voice", () => true, undefined, false)).toEqual([])
  })
})
