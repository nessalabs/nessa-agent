import { describe, expect, it } from "vitest"

import { starterName, starters } from "./starters"

describe("the examples of an empty page", () => {
  it("[WORKFLOW-035|test|an-example-fills-the-box] names a workflow after the example its words came from, and no other", () => {
    for (const { name, words } of starters) {
      expect(starterName(`${words} `)).toBe(name)
      expect(starterName(`${words} And send it to Maya.`)).toBeUndefined()
    }
    expect(starterName("")).toBeUndefined()
  })
})
