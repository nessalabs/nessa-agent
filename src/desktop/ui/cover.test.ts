// @vitest-environment jsdom
import { afterEach, expect, it } from "vitest"
import { coverRegion } from "./cover"

const region = () => {
  const root = document.createElement("div")
  const body = document.createElement("div")
  body.className = "workspace-pane-body"
  Object.defineProperty(body, "offsetWidth", { value: 864 })
  Object.defineProperty(body, "offsetHeight", { value: 728 })
  root.append(body)
  document.body.append(root)
  return { root, body }
}

afterEach(() => {
  document.body.replaceChildren()
})

it("writes the skipped box's size before the cover, and clears it when the cover lifts", () => {
  const { root, body } = region()
  const covering = coverRegion(root)
  expect(root.hasAttribute("data-under-cover")).toBe(true)
  expect(body.style.containIntrinsicInlineSize).toBe("864px")
  expect(body.style.containIntrinsicBlockSize).toBe("728px")
  covering.release()
  expect(root.hasAttribute("data-under-cover")).toBe(false)
  expect(body.style.containIntrinsicInlineSize).toBe("")
  expect(body.dataset.coverSize).toBeUndefined()
})

it("keeps the written size until the last cover lifts", () => {
  const { root, body } = region()
  const first = coverRegion(root)
  const second = coverRegion(root)
  first.release()
  expect(body.style.containIntrinsicInlineSize).toBe("864px")
  expect(root.hasAttribute("data-under-cover")).toBe(true)
  second.release()
  expect(body.style.containIntrinsicInlineSize).toBe("")
  expect(root.hasAttribute("data-under-cover")).toBe(false)
})
