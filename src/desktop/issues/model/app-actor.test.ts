import { describe, expect, it } from "vitest"
import { appActorName } from "./app-actor"

describe("PLUGIN-010", () => {
  it("names the app and the person it acted for", () => {
    const actor = { kind: "app", id: "student-workspace", person: "p-1" } as const
    expect(appActorName(actor)).toBe("Student workspace for you")
    expect(appActorName(actor, (id) => (id === "p-1" ? "Ada" : id))).toBe(
      "Student workspace for Ada",
    )
  })
})
