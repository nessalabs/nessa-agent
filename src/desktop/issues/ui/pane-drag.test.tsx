// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { BrowserRuntimeProvider } from "../../browser/browser-runtime"
import { PageSlot, SlottedPage } from "../../browser/page-slot"
import { usePaneDrag } from "./pane-drag"

function Area({ onPress }: { onPress: (handle: HTMLElement) => void }) {
  const area = usePaneDrag(onPress)
  return (
    <div ref={area}>
      <header data-drag-pane={1} />
      <PageSlot pageId="web:1" pane={2} multi />
    </div>
  )
}

it("[SPLITCHAT-005|component|drag-a-page] hears a press on a chat's bar and on a page's bar, and none on a button", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const onPress = vi.fn()
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <BrowserRuntimeProvider>
        <Area onPress={(handle) => onPress(handle.dataset.dragPane)} />
        <SlottedPage pageId="web:1">
          {(at) => (
            <div data-drag-pane={at?.pane}>
              <button type="button">Reload</button>
            </div>
          )}
        </SlottedPage>
      </BrowserRuntimeProvider>,
    ),
  )
  const press = (at: string) =>
    host
      .querySelector(at)
      ?.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }))
  press('[data-drag-pane="1"]')
  press('[data-drag-pane="2"]')
  press("button")
  expect(onPress.mock.calls).toEqual([["1"], ["2"]])
  await act(async () => root.unmount())
  host.remove()
})
