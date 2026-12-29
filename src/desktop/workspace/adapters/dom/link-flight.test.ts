// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { flyFromLink, flyToLink, poseAt } from "./link-flight"
import { originBox, originOf, rememberOrigin } from "./link-origin"

const box = (left: number, top: number, width: number, height: number) =>
  new DOMRect(left, top, width, height)

let link: HTMLElement
let panel: HTMLElement
let finish: (() => void)[]

beforeEach(() => {
  document.body.innerHTML = `
    <p><a href="https://one.test/">one</a></p>
    <div data-slot="dialog-overlay">
      <div role="dialog" id="pop-up" data-link-preview="https://one.test/">
        <div data-slot="dialog-surface"><h2 id="name">One</h2></div>
      </div>
    </div>`
  link = document.querySelector("a")!
  panel = document.querySelector("#pop-up")!
  panel.style.setProperty("--link-flight-out", "200ms")
  panel.style.setProperty("--link-flight-back", "200ms")
  link.getClientRects = () => [box(100, 50, 40, 20)] as unknown as DOMRectList
  for (const each of [panel, panel.firstElementChild!])
    each.getBoundingClientRect = () => box(20, 20, 800, 600)
  finish = []
  Element.prototype.animate = vi.fn(() => {
    let stop = (_: unknown) => {}
    const finished = new Promise<void>((resolve, reject) => {
      finish.push(resolve)
      stop = reject
    })
    return { finished, cancel: () => stop("cancelled") } as unknown as Animation
  })
})

afterEach(() => {
  document.body.replaceChildren()
  Reflect.deleteProperty(Element.prototype, "animate")
})

const atOnce = (_: HTMLElement, then: () => void) => {
  then()
  return () => {}
}
const origin = () => {
  rememberOrigin("a", link, { x: 110, y: 60 })
  return originOf("a")!
}
const land = async () => {
  finish.forEach((done) => done())
  await new Promise((resolve) => setTimeout(resolve))
}

it("[LINKPOP-008|unit|pose] puts the pop-up's top edge exactly over the link", () => {
  expect(poseAt(box(100, 50, 40, 20), box(20, 20, 800, 600))).toEqual({
    transform: "translate(80px, 30px) scale(0.05)",
    clipPath: "inset(0px 0px 200px 0px round 80px)",
  })
})

it("[LINKPOP-008|unit|own-link] knows only the last pop-up's link, on the line clicked, while it can be seen", () => {
  link.getClientRects = () =>
    [box(400, 50, 40, 20), box(10, 70, 90, 20)] as unknown as DOMRectList
  rememberOrigin("a", link, { x: 20, y: 80 })
  const from = originOf("a")!
  expect(originBox(from)).toMatchObject({ left: 10, top: 70 })
  expect(originOf("b")).toBeNull()
  link.getClientRects = () => [box(10, -200, 90, 20)] as unknown as DOMRectList
  expect(originBox(from)).toBeNull()
  link.remove()
  expect(originBox(from)).toBeNull()
})

it("[LINKPOP-008|unit|page-waits] marks the pop-up as flying until it lands, and stops when it is taken away", async () => {
  const landed = vi.fn()
  const surface = panel.firstElementChild!
  flyFromLink(panel, origin(), atOnce, landed)
  expect(surface.hasAttribute("data-page-flight")).toBe(true)
  expect(landed).not.toHaveBeenCalled()
  await land()
  expect(landed).toHaveBeenCalledOnce()
  expect(surface.hasAttribute("data-page-flight")).toBe(false)
  expect(document.querySelector(".link-flight-words")).toBeNull()

  const never = vi.fn()
  flyFromLink(panel, origin(), atOnce, never)()
  await land()
  expect(never).not.toHaveBeenCalled()
  expect(surface.hasAttribute("data-page-flight")).toBe(false)
  expect(document.querySelector(".link-flight-words")).toBeNull()
})

it("[LINKPOP-008|unit|copy] flies a copy that is no dialog and has no names, and takes it away when it lands", async () => {
  const landed = vi.fn()
  flyToLink(panel, origin(), landed)
  const copy = document.querySelector("[data-link-flight]")!
  expect(copy.textContent).toContain("One")
  expect(link.hasAttribute("data-link-away")).toBe(true)
  expect(copy.querySelectorAll("[id], [role], [href], [data-link-preview]").length).toBe(
    0,
  )
  await land()
  expect(landed).toHaveBeenCalledOnce()
  expect(copy.isConnected).toBe(false)
  expect(link.hasAttribute("data-link-away")).toBe(false)
})

it("[LINKPOP-008|unit|held] keeps the page waiting while the pop-up is held, and never starts once taken away", () => {
  let free = () => {}
  const stopped = vi.fn()
  const surface = panel.firstElementChild!
  const stop = flyFromLink(
    panel,
    origin(),
    (_, then) => {
      free = then
      return stopped
    },
    vi.fn(),
  )
  expect(surface.hasAttribute("data-page-flight")).toBe(true)
  expect(document.querySelector(".link-flight-words")).toBeNull()
  free()
  expect(document.querySelector(".link-flight-words")).not.toBeNull()
  stop()
  expect(stopped).toHaveBeenCalledOnce()
  expect(surface.hasAttribute("data-page-flight")).toBe(false)
})

it("[LINKPOP-008|unit|presses] takes no presses, even where the pop-up said it takes them", () => {
  panel.style.pointerEvents = "auto"
  panel.parentElement!.style.pointerEvents = "auto"
  flyToLink(panel, origin(), () => {})
  const copy = document.querySelector<HTMLElement>("[data-link-flight]")!
  expect(copy.style.pointerEvents).toBe("none")
  expect((copy.firstElementChild as HTMLElement).style.pointerEvents).toBe("none")
})

it("[LINKPOP-008|unit|same-link] brings the link back only when its latest copy lands", async () => {
  flyToLink(panel, origin(), () => {})
  const first = finish.splice(0)
  flyToLink(panel, origin(), () => {})
  expect(document.querySelectorAll("[data-link-flight] [data-link-away]").length).toBe(0)
  first.forEach((done) => done())
  await new Promise((resolve) => setTimeout(resolve))
  expect(link.hasAttribute("data-link-away")).toBe(true)
  await land()
  expect(link.hasAttribute("data-link-away")).toBe(false)
})

it("[LINKPOP-008|unit|wrapped] shows only the clicked line's words of a link over two lines", () => {
  link.getClientRects = () =>
    [box(400, 50, 40, 20), box(10, 70, 90, 20)] as unknown as DOMRectList
  link.textContent = "ab cd"
  const at = vi.spyOn(document, "createRange").mockImplementation(() => {
    let start = 0
    return {
      setStart: (_: Node, to: number) => (start = to),
      setEnd: () => {},
      getBoundingClientRect: () =>
        start < 3 ? box(400 + start * 10, 50, 10, 20) : box(start * 10 - 20, 70, 10, 20),
    } as unknown as Range
  })
  rememberOrigin("a", link, { x: 20, y: 80 })
  flyToLink(panel, originOf("a")!, () => {})
  at.mockRestore()
  expect(document.querySelector(".link-flight-words")!.textContent).toBe("cd")
})
