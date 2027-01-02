import { expect, it } from "vitest"
import {
  answerOutsideApp,
  clearHistory,
  downloadRows,
  loadTrail,
  openTabFrom,
  permissionRow,
  searchHistory,
  swipeStrokeFrom,
  visitRow,
} from "./browser-everyday"

it("skips a corrupt download row and keeps the valid one", () => {
  expect(
    downloadRows([
      { id: "d1", name: "a.pdf", state: "saved", canOpen: true },
      { id: "d2" },
      { name: "gone", state: "saved", canOpen: false },
      { id: "d3", name: "b.pdf", state: "nope", canOpen: false },
    ]),
  ).toEqual([{ id: "d1", name: "a.pdf", state: "saved", canOpen: true }])
})

it("reads a permission and a visit only when both fields are present", () => {
  expect(permissionRow({ prompt: "camera", answer: "allow" })).toEqual({
    prompt: "camera",
    answer: "allow",
  })
  expect(permissionRow({ prompt: "camera" })).toBeNull()
  expect(visitRow({ url: "https://example.com/a", title: "A" })).toEqual({
    url: "https://example.com/a",
    title: "A",
  })
  expect(visitRow({ url: "https://example.com/a" })).toBeNull()
})

it("keeps a private open-tab, says which asks for a preview, and drops a payload with no address", () => {
  expect(
    openTabFrom({
      key: "view",
      url: "https://example.com/a",
      private: true,
      preview: true,
    }),
  ).toEqual({
    key: "view",
    url: "https://example.com/a",
    private: true,
    preview: true,
  })
  expect(openTabFrom({ key: "view", url: "https://example.com/a" })).toEqual({
    key: "view",
    url: "https://example.com/a",
    private: false,
    preview: false,
  })
  expect(openTabFrom({ key: "view", private: true })).toBeNull()
})

it("does not search history outside the desktop app", async () => {
  expect(await searchHistory("web:1", "example")).toBeNull()
})

it("[PAGESWIPE-007|test] reads a trail whole or not at all", async () => {
  let answer: unknown = null
  answerOutsideApp({ answer: () => answer, listen: () => () => undefined })
  const row = { url: "https://a.test/", title: "" }
  answer = { kind: "trail", rows: [row] }
  expect(await loadTrail("k", "back")).toEqual([row])
  for (const bad of [
    null,
    { kind: "trail" },
    { kind: "trail", rows: [row, { url: "" }] },
    { kind: "refused", message: "Browser pane closed" },
  ]) {
    answer = bad
    expect(await loadTrail("k", "back")).toBeNull()
  }
  answerOutsideApp(null)
})

it("[PAGESWIPE-001|test] reads a stroke only with a known phase and real distances", () => {
  const stroke = { key: "k", fingers: "moved", dx: 1, dy: -2 }
  expect(swipeStrokeFrom(stroke)).toEqual(stroke)
  for (const bad of [
    null,
    { ...stroke, key: "" },
    { ...stroke, fingers: "gliding" },
    { ...stroke, dx: "1" },
    { ...stroke, dy: Number.NaN },
  ])
    expect(swipeStrokeFrom(bad)).toBeNull()
})

it("says why clearing the history was refused", async () => {
  let answer: unknown = { kind: "refused", message: "Some history is left" }
  answerOutsideApp({ answer: () => answer, listen: () => () => undefined })
  expect(await clearHistory()).toBe("Some history is left")
  answer = { kind: "ok" }
  expect(await clearHistory()).toBeNull()
  answerOutsideApp(null)
})
