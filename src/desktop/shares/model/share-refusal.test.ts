import { expect, it } from "vitest"
import { ShareRefused, shareChanged, shareRefusalText } from "./share-refusal"

const refused = (refusal: ShareRefused["refusal"]) =>
  new ShareRefused(refusal, new Error("refused"))

it("says why a share was refused, and to try again when nobody knows why", () => {
  expect(shareRefusalText(refused("not_allowed"))).toBe(
    "Only someone in the owning group can share it.",
  )
  expect(shareRefusalText(refused("full"))).toBe(
    "This is shared with as many people as it can be.",
  )
  expect(shareRefusalText(refused("unavailable"))).toBe(
    "That didn't go through. Try again.",
  )
  expect(shareRefusalText(new Error("socket closed"))).toBe(
    "That didn't go through. Try again.",
  )
})

it("knows a share that moved under the window from any other refusal", () => {
  expect(shareChanged(refused("changed"))).toBe(true)
  expect(shareChanged(refused("share-gone"))).toBe(false)
  expect(shareChanged(new Error("revision_moved"))).toBe(false)
})
