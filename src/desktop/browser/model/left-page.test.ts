import { expect, it } from "vitest"
import { leftPageOf, tintOfLeft } from "./left-page"
import { noTint, stepTint } from "./page-tint"

const url = "https://a.test/"
const red = stepTint(noTint, { kind: "read", url, color: "#e15234", cause: "clock" })

it("[BROWTAB-008|unit|picture] keeps a picture of the page that was asked for, with its color", () => {
  const left = leftPageOf(url, { url, snapshot: "data:image/jpeg;base64,x" }, red)
  expect(left).toEqual({ url, image: "data:image/jpeg;base64,x", color: "#e15234" })
  expect(tintOfLeft(left)).toEqual(red)
})

it("[BROWTAB-008|unit|no-picture] keeps nothing without a picture, or when the page moved", () => {
  expect(leftPageOf(url, null, red)).toBeNull()
  expect(leftPageOf(url, { url, snapshot: null }, red)).toBeNull()
  expect(leftPageOf(url, { url: "https://b.test/", snapshot: "x" }, red)).toBeNull()
  expect(tintOfLeft(null)).toBe(noTint)
  expect(tintOfLeft(leftPageOf(url, { url, snapshot: "x" }, noTint))).toBe(noTint)
})
