import { durationToken, motionToken } from "../../../adapters/motion"
import { onOneLine, originBox, type LinkOrigin } from "./link-origin"

const linkRadius = 4
const copiedStyles = [
  "font",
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

function copyLook(from: Element, to: Element): void {
  if (!(to instanceof HTMLElement || to instanceof SVGElement)) return
  const look = getComputedStyle(from)
  for (const name of copiedStyles) to.style.setProperty(name, look.getPropertyValue(name))
  Array.from(from.children).forEach((child, at) => {
    const copy = to.children[at]
    if (copy) copyLook(child, copy)
  })
}

const names = /^(id|role|tabindex|href|aria-.*|data-link-preview)$/

function anonymous(root: HTMLElement): void {
  for (const element of [root, ...root.querySelectorAll<HTMLElement>("*")]) {
    if (element.namespaceURI !== root.namespaceURI) continue
    for (const name of element.getAttributeNames())
      if (names.test(name)) element.removeAttribute(name)
  }
}

function wordsOf({ link }: LinkOrigin, box: DOMRect, panel: DOMRect): HTMLElement {
  const words = link.cloneNode(true) as HTMLElement
  copyLook(link, words)
  anonymous(words)
  if (getComputedStyle(link).display === "inline") words.style.display = "block"
  const layer = document.createElement("div")
  layer.setAttribute("aria-hidden", "true")
  layer.className = "link-flight-words"
  Object.assign(words.style, {
    boxSizing: "border-box",
    width: `${box.width}px`,
    height: `${box.height}px`,
    lineHeight: `${box.height}px`,
    whiteSpace: "nowrap",
    transform: `scale(${panel.width / box.width})`,
    transformOrigin: "0 0",
  })
  Object.assign(layer.style, {
    left: `${panel.left}px`,
    top: `${panel.top}px`,
    width: `${panel.width}px`,
    height: `${panel.height}px`,
  })
  layer.append(words)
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

function whenOver(flights: readonly Animation[], done: () => void): void {
  void Promise.all(flights.map((flight) => flight.finished)).then(done, () => undefined)
}

export function flyFromLink(
  panel: HTMLElement,
  origin: LinkOrigin,
  landed: () => void,
): () => void {
  const surface = surfaceOf(panel)
  const overlay = overlayOf(panel)
  const link = originBox(origin)
  const duration = durationToken(panel, "--link-flight-out")
  if (!surface || !overlay || !link || !duration) {
    landed()
    return () => {}
  }
  const box = surface.getBoundingClientRect()
  const timing = {
    duration,
    easing: motionToken(panel, "--desktop-ease") ?? "ease-out",
    fill: "both" as const,
  }
  const path = [
    poseAt(link, box),
    restingPose(getComputedStyle(surface).borderTopLeftRadius),
  ]
  surface.setAttribute("data-page-flight", "")
  const flights = [
    surface.animate(path, timing),
    overlay.animate([noBackdrop, backdropOf(getComputedStyle(overlay))], timing),
  ]
  const words = onOneLine(origin) ? wordsOf(origin, link, box) : null
  if (words) {
    overlay.after(words)
    flights.push(
      words.animate(path, timing),
      words.animate(
        [{ opacity: 1 }, { opacity: 0, offset: 0.7 }, { opacity: 0 }],
        timing,
      ),
    )
  }
  const clear = () => {
    words?.remove()
    flights.forEach((flight) => flight.cancel())
    surface.removeAttribute("data-page-flight")
  }
  whenOver(flights, () => {
    clear()
    landed()
  })
  return clear
}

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
  const path = [poseOf(now, restingPose(now.borderTopLeftRadius)), poseAt(link, box)]
  const timing = {
    duration,
    easing: motionToken(panel, "--desktop-ease") ?? "ease-out",
    fill: "both" as const,
  }
  const dim = backdropOf(getComputedStyle(overlay))
  const ghost = overlay.cloneNode(false) as HTMLElement
  const frame = panel.cloneNode(false) as HTMLElement
  const page = stillCopy(surface)
  for (const each of [ghost, frame]) {
    anonymous(each)
    each.removeAttribute("data-slot")
  }
  ghost.setAttribute("aria-hidden", "true")
  ghost.setAttribute("data-link-flight", "")
  ghost.setAttribute("data-browser-card", "")
  frame.append(page)
  ghost.append(frame)
  const words = onOneLine(origin) ? wordsOf(origin, link, box) : null
  if (words) {
    ghost.append(words)
    origin.link.setAttribute("data-link-away", "")
  }
  overlay.after(ghost)
  const flights = [
    page.animate(path, timing),
    page.animate([{ opacity: 1 }, { opacity: 1, offset: 0.85 }, { opacity: 0 }], timing),
    ghost.animate([dim, noBackdrop], timing),
  ]
  if (words)
    flights.push(
      words.animate(path, timing),
      words.animate(
        [{ opacity: 0 }, { opacity: 0, offset: 0.6 }, { opacity: 1 }],
        timing,
      ),
    )
  whenOver(flights, () => {
    ghost.remove()
    origin.link.removeAttribute("data-link-away")
    landed()
  })
}
