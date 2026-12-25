import {
  noPress,
  stepTitlebarPress,
  type Holds,
  type TitlebarEvent,
  type WindowAct,
} from "../model/titlebar-press"

export interface TitlebarHost {
  move(): Promise<void>
  zoom(): Promise<void>
}

export const holdsItsPress = [
  "a[href]",
  "button",
  "input",
  "select",
  "textarea",
  "label",
  "summary",
  "audio[controls]",
  "video[controls]",
  '[contenteditable]:not([contenteditable="false"])',
  '[tabindex]:not([tabindex^="-"])',
  '[draggable="true"]',
  ...[
    "application",
    "button",
    "checkbox",
    "combobox",
    "link",
    "listbox",
    "menu",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "scrollbar",
    "separator",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "textbox",
    "treeitem",
  ].map((role) => `[role="${role}"]`),
  "[data-radix-popper-content-wrapper]",
].join(",")

const holdsItsDrag = "[data-drag-pane], [data-drag-item]"

const framePress = "nessa:frame-titlebar"

export interface FramePress {
  readonly act: WindowAct
  readonly y: number
}

export function framePressed(frame: HTMLIFrameElement, press: FramePress): boolean {
  return !frame.dispatchEvent(
    new CustomEvent<FramePress>(framePress, {
      bubbles: true,
      cancelable: true,
      detail: press,
    }),
  )
}

function onScrollbar({ target, clientX }: MouseEvent): boolean {
  if (!(target instanceof HTMLElement) || target.clientWidth === 0) return false
  const { overflowY } = getComputedStyle(target)
  const end = target.getBoundingClientRect().left + target.clientLeft + target.clientWidth
  return (overflowY === "auto" || overflowY === "scroll") && clientX >= end
}

function holdsOf(event: MouseEvent): Holds {
  const path = event
    .composedPath()
    .filter((each): each is Element => each instanceof Element)
  if (onScrollbar(event) || path.some((element) => element.matches(holdsItsPress)))
    return "press"
  return path.some((element) => element.matches(holdsItsDrag)) ? "drag" : "nothing"
}

export function followTitlebar(document: Document, host: TitlebarHost): () => void {
  const view = document.defaultView
  if (!view) return () => {}
  const row = document.createElement("div")
  row.setAttribute("aria-hidden", "true")
  row.dataset.titlebarRow = ""
  row.style.cssText =
    "position:fixed;top:0;left:0;width:0;height:var(--desktop-titlebar-height);visibility:hidden;pointer-events:none"
  document.body.append(row)
  const inRow = (y: number) => y < row.getBoundingClientRect().bottom
  const perform = (act: WindowAct) =>
    void (act === "move" ? host.move() : host.zoom()).catch((error: unknown) =>
      console.warn(`The titlebar could not ${act} the window`, error),
    )
  let state = noPress
  const step = (event: TitlebarEvent) => {
    const next = stepTitlebarPress(state, event)
    state = next.state
    if (next.act) perform(next.act)
  }
  const at = (event: MouseEvent) => ({ x: event.clientX, y: event.clientY })
  const press = (event: MouseEvent) => {
    const holds = event.button === 0 && inRow(event.clientY) ? holdsOf(event) : "press"
    if (holds === "nothing") event.preventDefault()
    step({ type: "press", at: at(event), clicks: event.detail, holds })
  }
  const move = (event: MouseEvent) =>
    step({ type: "move", at: at(event), held: (event.buttons & 1) === 1 })
  const release = (event: MouseEvent) => step({ type: "release", at: at(event) })
  const pressedInFrame = (event: Event) => {
    const { act, y } = (event as CustomEvent<FramePress>).detail
    const top = (event.target as Element).getBoundingClientRect().top
    if (!inRow(top + y)) return
    event.preventDefault()
    perform(act)
  }
  view.addEventListener("mousedown", press, true)
  view.addEventListener("mousemove", move, true)
  view.addEventListener("mouseup", release, true)
  view.addEventListener(framePress, pressedInFrame)
  return () => {
    view.removeEventListener("mousedown", press, true)
    view.removeEventListener("mousemove", move, true)
    view.removeEventListener("mouseup", release, true)
    view.removeEventListener(framePress, pressedInFrame)
    row.remove()
  }
}
