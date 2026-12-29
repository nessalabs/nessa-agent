import { durationToken, motionToken } from "../../../adapters/motion"
import { originBox, type LinkOrigin } from "./link-origin"

const linkRadius = 4
const textStyles = [
  "font-family",
  "font-size",
  "font-weight",
  "font-style",
  "font-stretch",
  "font-variant-numeric",
  "font-feature-settings",
  "line-height",
  "direction",
  "text-align",
  "overflow-wrap",
  "word-break",
  "white-space",
]
const copiedStyles = [
  ...textStyles,
  "letter-spacing",
  "color",
  "fill",
  "stroke",
  "display",
  "align-items",
  "gap",
  "width",
  "height",
  "padding",
  "border",
  "border-radius",
  "background-color",
  "text-decoration",
  "vertical-align",
]

const overlayOf = (panel: HTMLElement) =>
  panel.closest<HTMLElement>('[data-slot="dialog-overlay"]')
const surfaceOf = (panel: HTMLElement) =>
  panel.querySelector<HTMLElement>('[data-slot="dialog-surface"]')

export interface FlightBox {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export function poseAt(link: FlightBox, panel: FlightBox) {
  const scale = link.width / panel.width
  const cut = Math.max(0, panel.height - link.height / scale)
  return {
    transform: `translate(${link.left - panel.left}px, ${link.top - panel.top}px) scale(${scale})`,
    clipPath: `inset(0px 0px ${cut}px 0px round ${linkRadius / scale}px)`,
  }
}

const whereDrawn = ({ left, top, width, height }: DOMRect) =>
  new DOMRect(left, Math.round(top), width, height)

const poseOf = (style: CSSStyleDeclaration, rest: ReturnType<typeof restingPose>) => ({
  transform: style.transform === "none" ? rest.transform : style.transform,
  clipPath: style.clipPath === "none" ? rest.clipPath : style.clipPath,
})

const restingPose = (radius: string) => ({
  transform: "translate(0px, 0px) scale(1)",
  clipPath: `inset(0px 0px 0px 0px round ${radius})`,
})

const backdropOf = ({ backgroundColor, backdropFilter }: CSSStyleDeclaration) => ({
  backgroundColor,
  backdropFilter: backdropFilter || "none",
})

const noBackdrop = { backgroundColor: "transparent", backdropFilter: "blur(0px)" }

function copyLook(from: Element, to: Element, names = copiedStyles): void {
  if (!(to instanceof HTMLElement || to instanceof SVGElement)) return
  const look = getComputedStyle(from)
  for (const name of names) to.style.setProperty(name, look.getPropertyValue(name))
  Array.from(from.children).forEach((child, at) => {
    const copy = to.children[at]
    if (copy) copyLook(child, copy)
  })
}

const names = /^(id|role|tabindex|href|aria-.*|data-link-(preview|away))$/

function anonymous(root: HTMLElement): void {
  for (const element of [root, ...root.querySelectorAll<HTMLElement>("*")]) {
    if (element.namespaceURI !== root.namespaceURI) continue
    for (const name of element.getAttributeNames())
      if (names.test(name)) element.removeAttribute(name)
  }
}

function blockAround(link: HTMLElement): HTMLElement {
  let block = link
  while (block.parentElement && getComputedStyle(block).display.startsWith("inline"))
    block = block.parentElement
  return block
}

function wordsOf(
  { link, line }: LinkOrigin,
  box: DOMRect,
  panel: DOMRect,
  place: (words: HTMLElement) => void,
): HTMLElement {
  const scale = panel.width / box.width
  const words = link.cloneNode(true) as HTMLElement
  copyLook(link, words)
  anonymous(words)
  const block = blockAround(link)
  const look = getComputedStyle(block)
  const around = block.getBoundingClientRect()
  const start = around.left + Number.parseFloat(look.paddingLeft)
  const end = around.right - Number.parseFloat(look.paddingRight)
  const first = link.getClientRects()[0] ?? box
  const indent = look.direction === "rtl" ? end - first.right : first.left - start
  const lines = document.createElement("div")
  copyLook(block, lines, textStyles)
  Object.assign(lines.style, {
    position: "relative",
    width: `${block === link ? box.width : end - start}px`,
    textIndent: block === link ? "0px" : `${indent}px`,
  })
  lines.append(words)
  const enlarged = document.createElement("div")
  Object.assign(enlarged.style, {
    clipPath: "inset(-2px)",
    width: `${box.width}px`,
    height: `${box.height}px`,
    transform: `scale(${scale})`,
    transformOrigin: "0 0",
  })
  enlarged.append(lines)
  const layer = document.createElement("div")
  layer.setAttribute("aria-hidden", "true")
  layer.className = "link-flight-words"
  Object.assign(layer.style, {
    left: `${panel.left}px`,
    top: `${panel.top}px`,
    width: `${panel.width}px`,
    height: `${panel.height}px`,
  })
  layer.append(enlarged)
  place(layer)
  const frame = enlarged.getBoundingClientRect()
  const copied = words.getClientRects()
  const drawn = copied[line] ?? copied[0]
  if (drawn) {
    lines.style.left = `${(frame.left - drawn.left) / scale}px`
    lines.style.top = `${(frame.top - drawn.top) / scale}px`
  }
  return layer
}

function stillPicture(picture: HTMLImageElement, copy: Element): void {
  const { naturalWidth, naturalHeight } = picture
  if (!picture.complete || !naturalWidth || !naturalHeight) return
  const canvas = document.createElement("canvas")
  canvas.width = naturalWidth
  canvas.height = naturalHeight
  canvas.className = picture.className
  canvas.style.cssText = picture.style.cssText
  canvas.getContext("2d")?.drawImage(picture, 0, 0)
  copy.replaceWith(canvas)
}

function stillCopy(surface: HTMLElement): HTMLElement {
  const copy = surface.cloneNode(true) as HTMLElement
  const pictures = copy.querySelectorAll("img")
  surface
    .querySelectorAll("img")
    .forEach((picture, at) => pictures[at] && stillPicture(picture, pictures[at]))
  copy.removeAttribute("data-page-flight")
  anonymous(copy)
  return copy
}

function whenOver(
  flights: readonly Animation[],
  done: () => void,
  stopped: () => void = done,
): void {
  void Promise.all(flights.map((flight) => flight.finished)).then(done, stopped)
}

export function flyFromLink(
  panel: HTMLElement,
  origin: LinkOrigin,
  whenFree: (overlay: HTMLElement, then: () => void) => () => void,
  landed: () => void,
): () => void {
  const surface = surfaceOf(panel)
  const overlay = overlayOf(panel)
  const duration = durationToken(panel, "--link-flight-out")
  if (!surface || !overlay || !duration) {
    landed()
    return () => {}
  }
  let words: HTMLElement | null = null
  let flights: readonly Animation[] = []
  const clear = () => {
    words?.remove()
    flights.forEach((flight) => flight.cancel())
    surface.removeAttribute("data-page-flight")
  }
  const land = () => {
    clear()
    landed()
  }
  surface.setAttribute("data-page-flight", "")
  const stopWaiting = whenFree(overlay, () => {
    const link = originBox(origin)
    if (!link) return land()
    const box = surface.getBoundingClientRect()
    const timing = {
      duration,
      easing: motionToken(panel, "--desktop-ease") ?? "ease-out",
      fill: "both" as const,
    }
    const path = [
      poseAt(whereDrawn(link), box),
      restingPose(getComputedStyle(surface).borderTopLeftRadius),
    ]
    words = wordsOf(origin, link, box, (layer) => overlay.after(layer))
    flights = [
      surface.animate(path, timing),
      overlay.animate([noBackdrop, backdropOf(getComputedStyle(overlay))], timing),
      words.animate(
        path.map(({ transform }) => ({ transform })),
        timing,
      ),
      words.animate(
        [{ opacity: 1 }, { opacity: 0, offset: 0.7 }, { opacity: 0 }],
        timing,
      ),
    ]
    whenOver(flights, land, () => undefined)
  })
  return () => {
    stopWaiting()
    clear()
  }
}

let trips = 0

export function flyToLink(
  panel: HTMLElement,
  origin: LinkOrigin,
  landed: () => void,
): void {
  const surface = surfaceOf(panel)
  const overlay = overlayOf(panel)
  const link = originBox(origin)
  const duration = durationToken(panel, "--link-flight-back")
  if (!surface || !overlay || !link || !duration) return
  const now = getComputedStyle(surface)
  const box = panel.getBoundingClientRect()
  const path = [
    poseOf(now, restingPose(now.borderTopLeftRadius)),
    poseAt(whereDrawn(link), box),
  ]
  const timing = {
    duration,
    easing: motionToken(panel, "--desktop-ease") ?? "ease-out",
    fill: "both" as const,
  }
  const fade = { ...timing, easing: "linear" }
  const dim = backdropOf(getComputedStyle(overlay))
  const ghost = overlay.cloneNode(false) as HTMLElement
  const frame = panel.cloneNode(false) as HTMLElement
  const page = stillCopy(surface)
  for (const each of [ghost, frame]) {
    anonymous(each)
    each.removeAttribute("data-slot")
  }
  for (const each of [ghost, frame, page]) each.style.pointerEvents = "none"
  ghost.setAttribute("aria-hidden", "true")
  ghost.setAttribute("data-link-flight", "")
  ghost.setAttribute("data-browser-card", "")
  frame.append(page)
  ghost.append(frame)
  overlay.after(ghost)
  const words = wordsOf(origin, link, box, (layer) => ghost.append(layer))
  const trip = String(++trips)
  if (origin.link.getClientRects().length === 1)
    origin.link.setAttribute("data-link-away", trip)
  const flights = [
    page.animate(path, timing),
    page.animate([{ opacity: 1 }, { opacity: 1, offset: 0.5 }, { opacity: 0 }], fade),
    ghost.animate([dim, noBackdrop], timing),
    words.animate(
      path.map(({ transform }) => ({ transform })),
      timing,
    ),
    words.animate(
      [
        { opacity: 0 },
        { opacity: 0, offset: 0.45 },
        { opacity: 1, offset: 0.8 },
        { opacity: 1 },
      ],
      fade,
    ),
  ]
  whenOver(flights, () => {
    ghost.remove()
    if (origin.link.getAttribute("data-link-away") === trip)
      origin.link.removeAttribute("data-link-away")
    landed()
  })
}
