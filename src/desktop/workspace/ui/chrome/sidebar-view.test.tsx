// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { SidebarViewState } from "../../model/sidebar-view"
import { PlaceContentProvider, PlaceView, SidebarViewProvider } from "./sidebar-view"

let root: Root
let container: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

const page = { view: "app", place: "devices", shared: null, appId: "notes" } as const
const tasks = { view: "tasks", place: "devices", shared: null, appId: null } as const

function show(state: SidebarViewState) {
  act(() =>
    root.render(
      <SidebarViewProvider value={{ state, dispatch: vi.fn() }}>
        <div className="workspace">
          <div className="workspace-content">
            <div data-pane-focused>
              <div className="desktop-composer">
                <textarea data-composer-field />
              </div>
            </div>
          </div>
          <button>Row</button>
          <PlaceContentProvider
            views={{}}
            appView={() => <iframe title="Notes" />}
            mountedAppIds={["notes"]}
          >
            <PlaceView />
          </PlaceContentProvider>
        </div>
      </SidebarViewProvider>,
    ),
  )
}

it("[APPREF-002|test|left-page-gives-the-keyboard] gives the keyboard to the chat in front when the page that has it is left", async () => {
  show(page)
  const frame = container.querySelector("iframe")
  frame?.focus()
  expect(document.activeElement).toBe(frame)
  show(tasks)
  expect(container.querySelector("iframe")).toBe(frame)
  expect(document.activeElement).not.toBe(frame)
  await vi.waitFor(() =>
    expect(document.activeElement).toBe(container.querySelector("textarea")),
  )
})

it("[APPREF-002|test|left-page-gives-the-keyboard] leaves the keyboard where the person put it", async () => {
  show(page)
  const row = container.querySelector("button")
  row?.focus()
  show(tasks)
  await new Promise((resolve) => setTimeout(resolve, 60))
  expect(document.activeElement).toBe(row)
})
