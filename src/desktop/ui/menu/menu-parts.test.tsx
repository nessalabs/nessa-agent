// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuCheckboxItem,
  MenuItem,
  MenuLabel,
  MenuSeparator,
  MenuShortcut,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "."

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  host.tabIndex = -1
  host.focus()
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

const render = (tree: ReactNode) => act(() => root.render(tree))
const menu = () => document.querySelector<HTMLElement>('[role="menu"]')
const item = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find((candidate) =>
    candidate.textContent?.startsWith(name),
  )

function Items({ onOpen, onPin }: { onOpen: () => void; onPin: () => void }) {
  return (
    <>
      <MenuLabel>Session</MenuLabel>
      <MenuItem onSelect={onOpen}>
        Open
        <MenuShortcut>↩</MenuShortcut>
      </MenuItem>
      <MenuSeparator />
      <MenuCheckboxItem
        checked={false}
        onSelect={(event) => {
          event.preventDefault()
          onPin()
        }}
      >
        Pinned
      </MenuCheckboxItem>
    </>
  )
}

it("draws a dropdown on the window's menu card and marks the chosen item as it closes", () => {
  const onOpen = vi.fn()
  render(
    <DropdownMenu defaultOpen modal={false}>
      <DropdownMenuTrigger>Menu</DropdownMenuTrigger>
      <DropdownMenuContent>
        <Items onOpen={onOpen} onPin={() => {}} />
      </DropdownMenuContent>
    </DropdownMenu>,
  )
  expect(menu()?.classList.contains("desktop-popover")).toBe(true)
  expect(menu()?.dataset.slot).toBe("dropdown-menu-content")
  const open = item("Open")
  act(() => open?.click())
  expect(onOpen).toHaveBeenCalledOnce()
  expect(open?.hasAttribute("data-chosen")).toBe(true)
})

it("renders the same items in a context menu, and a kept-open item is not chosen", () => {
  const onPin = vi.fn()
  render(
    <ContextMenu modal={false}>
      <ContextMenuTrigger>Row</ContextMenuTrigger>
      <ContextMenuContent className="extra">
        <Items onOpen={() => {}} onPin={onPin} />
      </ContextMenuContent>
    </ContextMenu>,
  )
  const row = [...host.querySelectorAll("span")].find(
    (node) => node.textContent === "Row",
  )
  act(() => {
    row?.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: 5,
        clientY: 5,
      }),
    )
  })
  expect(menu()?.dataset.slot).toBe("context-menu-content")
  expect(menu()?.className).toContain("desktop-popover extra")
  expect(item("Open")?.dataset.slot).toBe("context-menu-item")
  const pinned = item("Pinned")
  act(() => pinned?.click())
  expect(onPin).toHaveBeenCalledOnce()
  expect(pinned?.hasAttribute("data-chosen")).toBe(false)
  expect(menu()?.dataset.state).toBe("open")
})

it("refuses a part drawn outside any menu, naming where it belongs", () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  expect(() => renderToStaticMarkup(<MenuItem>Loose</MenuItem>)).toThrow(
    "MenuItem belongs inside a DropdownMenuContent or ContextMenuContent",
  )
  vi.restoreAllMocks()
})

it("draws an open submenu beside its menu, not inside the menu's own surface that clips it", async () => {
  await render(
    <DropdownMenu open modal={false}>
      <DropdownMenuTrigger>Menu</DropdownMenuTrigger>
      <DropdownMenuContent>
        <MenuItem>New Chat</MenuItem>
        <MenuSub open>
          <MenuSubTrigger>Move To</MenuSubTrigger>
          <MenuSubContent>
            <MenuItem>Left Column</MenuItem>
          </MenuSubContent>
        </MenuSub>
      </DropdownMenuContent>
    </DropdownMenu>,
  )
  const menus = [...document.querySelectorAll<HTMLElement>('[role="menu"]')]
  const sub = menus.find((each) => each.textContent?.startsWith("Left Column"))
  const top = menus.find((each) => each.textContent?.startsWith("New Chat"))
  expect(sub).toBeDefined()
  expect(top?.contains(sub ?? null)).toBe(false)
  expect(sub?.classList.contains("desktop-popover")).toBe(true)
})
