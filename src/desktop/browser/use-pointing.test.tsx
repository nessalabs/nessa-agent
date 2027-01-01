// @vitest-environment jsdom
import { act, useRef } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ElementTarget } from "./element-target"
import { usePointing, type PointingControls } from "./use-pointing"

type Asked = { kind: string; on?: boolean; keep?: string[]; taken?: string | null }

const host = vi.hoisted(() => ({
  pane: (_key: string, _action: unknown): Promise<unknown> => Promise.resolve(null),
}))
vi.mock("../../host/window", async (original) => ({
  ...(await original<typeof import("../../host/window")>()),
  previewPane: (key: string, action: unknown) => host.pane(key, action),
}))

const url = "http://localhost:4173/"
const element = {
  id: "1-1",
  x: 0.5,
  y: 0.5,
  kind: "button",
  name: "Save",
  label: "button",
  selector: "button",
  width: 10,
  height: 10,
  styles: "",
  html: "<button>",
}

let root: Root
let shown: PointingControls
let generation = 0
let answer: (page: unknown) => void
let added: string[]
let asks: Asked[]

function Page({ target }: { target: ElementTarget }) {
  const region = useRef<HTMLDivElement>(null)
  const page = useRef({
    key: () => "page",
    settled: () => true,
    generation: () => generation,
  })
  shown = usePointing(region, page.current, true, target)
  return (
    <div data-dialog="" tabIndex={-1}>
      <div ref={region}>
        <div className="browser-address-box">
          <input aria-label="Address" />
          <button type="button">Stop selecting</button>
        </div>
      </div>
      <input aria-label="Chat" />
      {shown.notice}
    </div>
  )
}

const flush = () => act(async () => void (await Promise.resolve()))

async function open(accepts = true) {
  const add: ElementTarget["add"] = (passage) => {
    added.push(passage.quote)
    if (accepts)
      root.render(<Page target={{ ...target, elements: [{ ...passage, id: "q" }] }} />)
    return accepts
      ? { added: true, quoteId: "q" }
      : { added: false, message: "This message is full." }
  }
  const target: ElementTarget = {
    elements: [],
    add,
    edit: () => true,
    remove: () => {},
  }
  await act(async () => root.render(<Page target={target} />))
  await act(async () => shown.toggle())
  await flush()
}

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const box = document.createElement("div")
  document.body.append(box)
  root = createRoot(box)
  generation = 0
  added = []
  asks = []
  host.pane = (_, action) => {
    const asked = action as Asked
    asks.push(asked)
    if (asked.kind === "snapshot") return new Promise((done) => (answer = done))
    return Promise.resolve(
      asked.on ? { url, pointed: { element, component: null } } : { url },
    )
  }
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.innerHTML = ""
})

const pictured = (from = url) =>
  act(async () => {
    answer({ url: from, snapshot: null })
    await Promise.resolve()
  })

it("[PAGEPOINT-003|test|late-pick] a pick reaches the message once its picture is taken", async () => {
  await open()
  await pictured()
  expect(added).toHaveLength(1)
})

it("[PAGEPOINT-001|test|component-named] a pick keeps its component when the press came between the two answers of the page", async () => {
  let looks = 0
  host.pane = (_, action) => {
    if ((action as Asked).kind === "snapshot")
      return Promise.resolve({ url, snapshot: null })
    const component = (looks += 1) > 1 ? { names: ["Form"], source: null } : null
    return Promise.resolve({ url, pointed: { element, component } })
  }
  await open()
  await flush()
  expect(added).toEqual([expect.stringContaining("React component: Form")])
})

it("[PAGEPOINT-003|test|late-pick] a pick from before picking stopped is dropped, also when it started again", async () => {
  await open()
  const late = answer
  await act(async () => shown.toggle())
  await act(async () => shown.toggle())
  await act(async () => {
    late({ url, snapshot: null })
    await Promise.resolve()
  })
  expect(added).toEqual([])
})

it("[PAGEPOINT-003|test|late-pick] a pick is dropped when the page changed while it was read", async () => {
  await open()
  await pictured("http://localhost:4173/next")
  expect(added).toEqual([])

  host.pane = (_, action) => {
    if ((action as Asked).kind === "snapshot") return Promise.resolve({ url })
    generation += 1
    return Promise.resolve({ url, pointed: { element, component: null } })
  }
  await act(async () => shown.look())
  await flush()
  expect(added).toEqual([])
})

it("[PAGEPOINT-003|test|late-pick] a pick is dropped when the same address loaded again while its picture was taken", async () => {
  await open()
  const before = host.pane
  host.pane = (key, action) =>
    (action as Asked).kind === "point" ? Promise.resolve({ url }) : before(key, action)
  await pictured()
  await flush()
  expect(added).toEqual([])
})

it("[PAGEPOINT-003|test|late-pick] a page let go while its picture was taken is not asked to pick again", async () => {
  await open()
  await act(async () => root.render(null))
  await pictured()
  await flush()
  expect(asks.filter(({ kind }) => kind === "point").at(-1)?.on).toBe(false)
  expect(added).toEqual([])
})

it("[PAGEPOINT-003|test|late-pick] a pick dropped because its page moved is let go, not added by the next look", async () => {
  await open()
  await act(async () => shown.look())
  await pictured("http://localhost:4173/next")
  await flush()
  expect(added).toEqual([])
  expect(asks.filter(({ kind }) => kind === "point").at(-1)?.taken).toBe("1-1")
})

it("[PAGEPOINT-001|test|number-stays] a look while the picture is taken never tells the page to forget the pick", async () => {
  await open()
  await act(async () => shown.look())
  await pictured()
  await flush()
  await act(async () => shown.moved())
  await flush()
  const told = asks.filter(({ taken }) => taken === "1-1")
  expect(told.length).toBeGreaterThan(0)
  for (const { keep } of told) expect(keep).toEqual(["1-1"])
})

it("[PAGEPOINT-003|test|late-pick] a refused pick is said once and the page is told to let it go", async () => {
  await open(false)
  await pictured()
  expect(document.body.textContent).toContain("This message is full.")
  await act(async () => shown.look())
  await flush()
  expect(added).toHaveLength(1)
  expect(asks.at(-1)).toMatchObject({ kind: "point", on: true, taken: "1-1" })
})

it("[PAGEPOINT-003|test|escape] Escape ends picking from the browser or the view around it, not from the chat", async () => {
  await open()
  const press = (from: Element | null) =>
    act(
      async () =>
        void from?.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        ),
    )
  await press(document.querySelector('[aria-label="Chat"]'))
  await press(document.querySelector('[aria-label="Address"]'))
  expect(shown.on).toBe(true)
  await press(document.querySelector("button"))
  expect(shown.on).toBe(false)
  await act(async () => shown.toggle())
  await press(document.querySelector("[data-dialog]"))
  expect(shown.on).toBe(false)
})
