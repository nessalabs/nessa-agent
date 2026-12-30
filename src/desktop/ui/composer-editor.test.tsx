// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import ComposerEditor from "./composer-editor"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

it("puts the caret after the draft when it is handed the focus", async () => {
  const nowhere = () => new DOMRect()
  Object.assign(Range.prototype, {
    getBoundingClientRect: nowhere,
    getClientRects: () => [nowhere()],
  })
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ComposerEditor
        value="a draft"
        onChange={() => {}}
        placeholder="Message"
        onPaste={() => {}}
        onKeyDown={() => {}}
        takesFocus={{ current: true }}
      />,
    ),
  )
  expect(document.activeElement).toBe(host.querySelector("[contenteditable=true]"))
  const caret = document.getSelection()
  expect(caret?.anchorNode?.textContent).toBe("a draft")
  expect(caret?.anchorOffset).toBe("a draft".length)
  act(() => root.unmount())
  host.remove()
})
