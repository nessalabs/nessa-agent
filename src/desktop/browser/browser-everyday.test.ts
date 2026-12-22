import { expect, it } from "vitest"
import {
  downloadRows,
  openTabFrom,
  permissionRow,
  searchHistory,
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
