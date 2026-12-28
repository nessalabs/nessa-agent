// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { movePane, singlePane, splitPane } from "../../model/pane-layout"
import { paneTabOrder } from "./tab-order"

HTMLElement.prototype.getClientRects = () =>
  [new DOMRect(0, 0, 10, 10)] as unknown as DOMRectList

function grid(keys: number[]) {
  const element = document.createElement("div")
  element.innerHTML = keys
    .map(
      (key) =>
        `<article data-pane-key="${key}"><button>Menu ${key}</button><textarea aria-label="Message ${key}"></textarea></article>`,
    )
    .join("")
  const after = document.createElement("button")
  after.textContent = "After"
  document.body.append(element, after)
  return { element, after }
}

const stop = (scope: HTMLElement, selector: string): Element => {
  const found = scope.querySelector(selector)
  if (!found) throw new Error(`no ${selector}`)
  return found
}

const tab = (target: Element, currentTarget: HTMLElement, shiftKey = false) => {
  let prevented = false
  paneTabOrder(layout)({
    key: "Tab",
    shiftKey,
    altKey: false,
    metaKey: false,
    ctrlKey: false,
    target,
    currentTarget,
    preventDefault: () => {
      prevented = true
    },
  } as never)
  return prevented
}

let layout = () => movePane(splitPane(singlePane("a"), 1, "right", "b"), 2, 1, "left")

describe("Tab through the panes", () => {
  it("goes from a pane's last stop to the pane on screen after it, not the one opened after it", () => {
    const { element, after } = grid([1, 2])
    const last2 = stop(element, '[data-pane-key="2"] textarea')
    expect(tab(last2, element)).toBe(true)
    expect(document.activeElement?.textContent).toBe("Menu 1")
    const last1 = stop(element, '[data-pane-key="1"] textarea')
    expect(tab(last1, element)).toBe(true)
    expect(document.activeElement).toBe(after)
    element.remove()
    after.remove()
  })

  it("goes back with Shift from a pane's first stop, and leaves stops inside a pane to the browser", () => {
    const { element, after } = grid([1, 2])
    const first1 = stop(element, '[data-pane-key="1"] button')
    expect(tab(first1, element, true)).toBe(true)
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Message 2")
    expect(tab(first1, element)).toBe(false)
    element.remove()
    after.remove()
    layout = () => movePane(splitPane(singlePane("a"), 1, "right", "b"), 2, 1, "left")
  })
})
