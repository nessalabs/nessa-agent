import { expect, it } from "vitest"
import sessions from "../../../../protocol/product/areas/sessions/schema.json"
import { aboutOf, longestAbout } from "./chat-base"

const { about } = sessions.$defs.SessionBase.properties

it("[THREADBRANCH-005|unit|the-first-words-of-a-new-chat] what is sent fits the protocol", () => {
  expect(longestAbout).toBeLessThanOrEqual(about.maxLength)
  expect(longestAbout * 3).toBeLessThanOrEqual(about["x-utf8MaxBytes"])
  expect(aboutOf(` ${"é".repeat(longestAbout + 1)}`).about).toHaveLength(longestAbout)
  expect(aboutOf(`${"a".repeat(longestAbout - 1)}😀`).about).toHaveLength(
    longestAbout - 1,
  )
  expect(aboutOf("  ")).toEqual({})
})
