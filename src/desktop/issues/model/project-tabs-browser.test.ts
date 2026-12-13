import { expect, it } from "vitest"
import { noTabs, openBrowser } from "./project-tabs"

it("opens a browser tab and selects an existing one for the same address", () => {
  const opened = openBrowser(noTabs, "https://example.com/a", 3)
  expect(opened.front).toBe("web:3")
  const again = openBrowser(opened, "https://example.com/a", 4)
  expect(again).toBe(opened)
  const other = openBrowser(opened, "https://example.com/b", 5)
  expect(other.front).toBe("web:5")
  expect(other.tabs.filter((tab) => tab.kind === "browser")).toHaveLength(2)
  const priv = openBrowser(other, "https://example.com/a", 6, true)
  const privateTab = priv.tabs.find((tab) => tab.kind === "browser" && tab.private)
  expect(privateTab?.kind === "browser" && privateTab.url).toBe("https://example.com/a")
  expect(priv.tabs.filter((tab) => tab.kind === "browser")).toHaveLength(3)
  expect(openBrowser(priv, "https://example.com/a", 7, true)).toBe(priv)
})
