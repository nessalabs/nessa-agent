type Child = Node | string | false | undefined

export function make<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  put: Partial<Omit<HTMLElementTagNameMap[Tag], "style">> & {
    readonly label?: string
  } = {},
  ...children: readonly Child[]
): HTMLElementTagNameMap[Tag] {
  const { label, ...rest } = put
  const element = Object.assign(document.createElement(tag), rest)
  if (label !== undefined) element.setAttribute("aria-label", label)
  element.append(...children.filter((child) => child !== false && child !== undefined))
  return element
}

export function button(
  text: string,
  press: () => void,
  className = "btn",
): HTMLButtonElement {
  const made = make("button", { type: "button", className }, text)
  made.addEventListener("click", press)
  return made
}

export function pressable(text: string, press: () => void, className: string) {
  const made = make("span", { className, role: "button", tabIndex: 0 }, text)
  made.addEventListener("click", press)
  made.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return
    event.preventDefault()
    if (!event.repeat) press()
  })
  return made
}

export function iconButton(
  name: IconName,
  label: string,
  press: () => void,
  className = "ic",
): HTMLButtonElement {
  const made = make("button", { type: "button", className, label }, icon(name))
  made.addEventListener("click", press)
  return made
}

const icons = {
  start:
    '<path fill="currentColor" stroke-width="1.2" d="M13.6 2.9 5 13.3a.7.7 0 0 0 .55 1.15h5.1l-1.15 6.35a.6.6 0 0 0 1.06.48L19 10.7a.7.7 0 0 0-.55-1.15h-5.1l1.31-6.15a.6.6 0 0 0-1.06-.5Z"/>',
  clock: '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
  if: '<path d="M16 3h5v5"/><path d="M8 3H3v5"/><path d="M12 22v-8.3a4 4 0 0 0-1.172-2.872L3 3"/><path d="m15 9 6-6"/>',
  ask: '<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>',
  agent:
    '<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>',
  script:
    '<path d="M10 12.5 8 15l2 2.5"/><path d="m14 12.5 2 2.5-2 2.5"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/>',
  stop: '<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  minus: '<path d="M5 12h14"/>',
  send: '<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  check: '<path d="M20 6 9 17l-5-5"/>',
  close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
} as const

export type IconName = keyof typeof icons

export function icon(name: IconName): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg")
  svg.setAttribute("class", "i")
  svg.setAttribute("viewBox", "0 0 24 24")
  svg.setAttribute("aria-hidden", "true")
  svg.innerHTML = icons[name]
  return svg
}

export function drag(
  start: PointerEvent,
  move: (event: PointerEvent) => void,
  done: (event: PointerEvent) => void,
): void {
  const mine = (event: PointerEvent) => event.pointerId === start.pointerId
  const moved = (event: PointerEvent) => {
    if (mine(event)) move(event)
  }
  const ended = (event: PointerEvent) => {
    if (!mine(event)) return
    window.removeEventListener("pointermove", moved)
    window.removeEventListener("pointerup", ended)
    window.removeEventListener("pointercancel", ended)
    done(event)
  }
  window.addEventListener("pointermove", moved)
  window.addEventListener("pointerup", ended)
  window.addEventListener("pointercancel", ended)
}
