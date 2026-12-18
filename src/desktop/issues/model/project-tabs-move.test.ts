import { describe, expect, it } from "vitest"
import { moveTab, type ProjectTabs } from "./project-tabs"

const tabs: ProjectTabs = {
  tabs: [
    { kind: "chat", id: "chat:a", sessionId: "a" },
    { kind: "chat", id: "chat:b", sessionId: "b" },
    { kind: "chat", id: "chat:c", sessionId: "c" },
  ],
  front: "chat:a",
}

describe("moving a tab", () => {
  it("puts the tab at the index among the others and keeps every tab once", () => {
    expect(moveTab(tabs, "chat:c", 0).tabs.map((tab) => tab.id)).toEqual([
      "chat:c",
      "chat:a",
      "chat:b",
    ])
    expect(moveTab(tabs, "chat:a", 9).tabs.map((tab) => tab.id)).toEqual([
      "chat:b",
      "chat:c",
      "chat:a",
    ])
  })

  it("leaves the tabs as they were for an unknown tab or the same place", () => {
    expect(moveTab(tabs, "chat:z", 0)).toBe(tabs)
    expect(moveTab(tabs, "chat:b", 1)).toBe(tabs)
  })
})
