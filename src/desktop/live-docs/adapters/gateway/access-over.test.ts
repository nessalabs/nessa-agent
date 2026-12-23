import { DocErrorCode } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { refused } from "../../testing/docs-room"
import { isAccessOver } from "./access-over"

it.each([
  [DocErrorCode.ArtifactNotFound, true],
  ["forbidden", true],
  [DocErrorCode.TemporarilyUnavailable, false],
  [DocErrorCode.NotAvailableYet, false],
  ["unknown_method", false],
])(
  "[DOCAWAY-003|test|can-not-tell] takes %s for the end of access: %s",
  (code, isOver) => {
    expect(isAccessOver(refused(code))).toBe(isOver)
  },
)

it("[DOCAWAY-003|test|can-not-tell] takes a lost connection for nothing", () => {
  expect(isAccessOver(new Error("offline"))).toBe(false)
})
