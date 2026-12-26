// @vitest-environment jsdom
import { act, Profiler } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { loadWorkspace, newSession, openBeside } from "../../adapters/store/commands"
import { paneFrame } from "../../../split-panes/testing"
import { placements as placementsOf } from "../../../split-panes/model/pane-sizing"
import { selectFocusedPaneKey, selectPanes } from "../../adapters/store/selectors"
import { useHeaderImage } from "../../../adapters/header-image"
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../../../ui/menu"
import { PaneMenuItems } from "./pane-menu"
import { ClockProvider } from "../../../../clock"
import { fakeSource, settle, testStore } from "../../testing"
import { Pane } from "./pane"

class Observer {
  observe(_target?: Element) {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  window.dispatchEvent(
    new CustomEvent("nessa:desktop-picture-in-conversations", { detail: "on" }),
  )
})

/** Where each pane is placed, as the grid places it. */
const placed = (store: ReturnType<typeof testStore>) => {
  const panes = selectPanes(store.getState())
  return panes ? placementsOf(panes.columns).panes : []
}

async function panes(withHome = false, onCommit?: () => void, multi = true) {
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  store.dispatch(openBeside({ sessionId: "c" }))
  if (withHome) store.dispatch(newSession({ beside: "bottom" }))
  await settle()
  const placements = placed(store)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Profiler id="pane-picture" onRender={() => onCommit?.()}>
            {placements.map((placement) => (
              <Pane
                key={placement.key}
                placement={placement}
                frame={paneFrame(placement)}
                multi={multi}
              />
            ))}
          </Profiler>
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(async () => new Promise((resolve) => setTimeout(resolve, 50)))
  return store
}

const slivers = () => [...host.querySelectorAll<HTMLElement>("[data-sliver]")]

it("registers home observation in the layout commit, before a paint can intervene", async () => {
  const observed = new Set<Element>()
  class WatchingObserver extends Observer {
    override observe(target?: Element) {
      if (target) observed.add(target)
    }
  }
  const before = globalThis.ResizeObserver
  globalThis.ResizeObserver = WatchingObserver
  const registeredAtCommit: boolean[] = []
  try {
    await panes(true, () => {
      const home = host.querySelector(".workspace-pane-home")
      if (home) registeredAtCommit.push(observed.has(home))
    })
    expect(registeredAtCommit.length).toBeGreaterThan(0)
    expect(registeredAtCommit.every(Boolean)).toBe(true)
  } finally {
    globalThis.ResizeObserver = before
  }
})

async function withPicture(check: () => Promise<void>) {
  URL.createObjectURL = () => "blob:picture"
  URL.revokeObjectURL = () => {}
  const extra = createRoot(document.createElement("div"))
  await act(async () => extra.render(<PictureChooser />))
  await act(async () => choosePicture(new Blob(["png"], { type: "image/png" })))
  await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
  await check()
  await act(async () => clearPicture())
  await act(async () => extra.unmount())
}

it("draws nothing over a conversation until a person chooses a picture", async () => {
  await panes()
  expect(slivers()).toHaveLength(0)
  await withPicture(async () => {
    expect(slivers()).toHaveLength(2)
    for (const sliver of slivers()) {
      expect(sliver.getAttribute("aria-hidden")).toBe("true")
      expect(sliver.querySelector("img")?.getAttribute("src")).toBe("blob:picture")
    }
  })
  expect(slivers()).toHaveLength(0)
})

it("keeps a new session's home plain, with Customize there to add a picture", async () => {
  await panes(true, undefined, false)
  const header = host.querySelector(".workspace-pane-home .desktop-header")
  expect(header?.querySelector("img, pre, svg:not(button svg)")).toBeNull()
  expect(header?.querySelector(".desktop-header-customize")).not.toBeNull()
  await withPicture(async () => {
    expect(header?.querySelector("img")?.getAttribute("src")).toBe("blob:picture")
  })
  expect(header?.querySelector("img")).toBeNull()
})

it("leaves a new session's home to its own header", async () => {
  await panes(true)
  await withPicture(async () => {
    const home = host.querySelector(".workspace-pane-home")?.closest(".workspace-pane")
    expect(home).not.toBeNull()
    expect(home?.querySelector("[data-sliver]")).toBeNull()
    expect(slivers()).not.toHaveLength(0)
  })
})

it("goes when Settings turns the picture in conversations off", async () => {
  await panes()
  await withPicture(async () => {
    expect(slivers()).toHaveLength(2)
    await act(async () => {
      window.dispatchEvent(
        new CustomEvent("nessa:desktop-picture-in-conversations", { detail: "off" }),
      )
    })
    expect(slivers()).toHaveLength(0)
  })
})

it("moves a GIF only in the focused pane; the others show its first frame", async () => {
  let made = 0
  URL.createObjectURL = () => `blob:picture-${++made}`
  URL.revokeObjectURL = () => {}
  Object.assign(globalThis, {
    createImageBitmap: async () => ({ width: 4, height: 2, close() {} }),
  })
  HTMLCanvasElement.prototype.getContext = (() => ({ drawImage() {} })) as never
  HTMLCanvasElement.prototype.toBlob = function (done: BlobCallback) {
    done(new Blob(["still"], { type: "image/png" }))
  }
  let choose: (blob: Blob) => void = () => {}
  function Chooser() {
    choose = useHeaderImage()[1]
    return null
  }
  const store = await panes()
  const extra = createRoot(document.createElement("div"))
  await act(async () => extra.render(<Chooser />))
  await act(async () => choose(new Blob(["gif"], { type: "image/gif" })))
  for (let tick = 0; tick < 5; tick++)
    await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
  const focused = selectFocusedPaneKey(store.getState())
  const pictureOf = (key: number | null) =>
    host.querySelector(`[data-pane-key="${key}"] [data-sliver] img`)?.getAttribute("src")
  const other = placed(store).find((placement) => placement.key !== focused)?.key
  expect(pictureOf(focused)).toBe("blob:picture-1")
  expect(pictureOf(other ?? null)).toBe("blob:picture-2")
  await act(async () => extra.unmount())
})

let choosePicture: (blob: Blob) => void = () => {}
let clearPicture: () => void = () => {}
function PictureChooser() {
  ;[, choosePicture, clearPicture] = useHeaderImage()
  return null
}

/**
 * The first pane's menu items, open. Not the pane's own "…" menu: that one is
 * modal, and a modal Radix menu loads a second React under Node (see
 * `server.deps.inline` in vitest.config.ts), so the items are shown in a
 * menu that is not.
 */
async function openPaneMenu(store: ReturnType<typeof testStore>, onChoose: () => void) {
  const pane = selectFocusedPaneKey(store.getState())
  const menu = document.createElement("div")
  document.body.append(menu)
  const menuRoot = createRoot(menu)
  await act(async () =>
    menuRoot.render(
      <Provider store={store}>
        <PictureChooser />
        <DropdownMenu open modal={false}>
          <DropdownMenuTrigger>…</DropdownMenuTrigger>
          <DropdownMenuContent>
            <PaneMenuItems
              pane={pane ?? 0}
              sessionId="c"
              moves={false}
              onChooseHeaderPicture={onChoose}
            />
          </DropdownMenuContent>
        </DropdownMenu>
      </Provider>,
    ),
  )
  return async () => {
    await act(async () => menuRoot.unmount())
    menu.remove()
  }
}

const menuItem = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (item) => item.textContent?.trim() === label,
  )

it("offers the header picture in a pane's menu, and removes it once there is one", async () => {
  const store = await panes()
  let asked = 0
  const close = await openPaneMenu(store, () => asked++)
  await act(async () => clearPicture())
  await act(async () => menuItem("Choose Header Picture…")?.click())
  expect(asked).toBe(1)
  expect(menuItem("Remove Header Picture")).toBeUndefined()
  await act(async () => choosePicture(new Blob(["png"], { type: "image/png" })))
  expect(menuItem("Remove Header Picture")).toBeDefined()
  await act(async () => menuItem("Remove Header Picture")?.click())
  expect(menuItem("Remove Header Picture")).toBeUndefined()
  await close()
})
