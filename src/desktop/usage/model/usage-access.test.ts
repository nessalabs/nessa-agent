import { describe, expect, it } from "vitest"
import { usageAccess, type UsageAccessRead } from "./usage-access"

describe("who is shown Usage and limits", () => {
  it("[USAGE-006|property|tab-follows-refusal] the tab is hidden only until the gateway answers and after it refuses as forbidden", () => {
    const reads: readonly UsageAccessRead[] = [
      { kind: "none" },
      { kind: "reading" },
      { kind: "answered" },
      { kind: "failed", forbidden: true },
      { kind: "failed", forbidden: false },
    ]
    expect(reads.map(usageAccess)).toEqual(["open", "unknown", "open", "closed", "open"])
  })
})
