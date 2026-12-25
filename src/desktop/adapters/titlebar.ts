import {
  holdsOf,
  noPress,
  stepTitlebarPress,
  type Point,
  type PressedOn,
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

export type FramePress =
  | {
      readonly type: "press"
      readonly at: Point
      readonly clicks: number
      readonly control: boolean
      readonly scrollEnds: readonly number[]
    }
  | Exclude<TitlebarEvent, { type: "press" }>

export function framePressed(frame: HTMLIFrameElement, press: FramePress): boolean {
  return !frame.dispatchEvent(
    new CustomEvent<FramePress>(framePress, {
      bubbles: true,
      cancelable: true,
      detail: press,
    }),
  )
}

function pressedOn(event: MouseEvent): PressedOn {
  const path = event
    .composedPath()
    .filter((each): each is Element => each instanceof Element)
  return {
    control: path.some((element) => element.matches(holdsItsPress)),
    carried: path.some((element) => element.matches(holdsItsDrag)),
    scrollEnds: path
      .filter(
        (element) =>
          element.scrollHeight > element.clientHeight &&
          /auto|scroll/.test(getComputedStyle(element).overflowY),
      )
      .map((element) => element.getBoundingClientRect().right),
  }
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
  const step = (event: TitlebarEvent): boolean => {
    const next = stepTitlebarPress(state, event)
    state = next.state
    if (next.act) perform(next.act)
    return next.act !== undefined
  }
  const at = (event: MouseEvent) => ({ x: event.clientX, y: event.clientY })
  const press = (event: MouseEvent) => {
    const holds =
      event.button === 0 && inRow(event.clientY)
        ? holdsOf(pressedOn(event), event.clientX)
        : "press"
    if (holds === "nothing") event.preventDefault()
    step({ type: "press", at: at(event), clicks: event.detail, holds })
  }
  const move = (event: MouseEvent) =>
    step({ type: "move", at: at(event), held: (event.buttons & 1) === 1 })
  const release = (event: MouseEvent) => step({ type: "release", at: at(event) })
  const pressedInFrame = (event: Event) => {
    const said = (event as CustomEvent<FramePress>).detail
    const top = (event.target as Element).getBoundingClientRect().top
    const acted = step(
      said.type === "press"
        ? {
            type: "press",
            at: said.at,
            clicks: said.clicks,
            holds: inRow(top + said.at.y)
              ? holdsOf({ ...said, carried: false }, said.at.x)
              : "press",
          }
        : said,
    )
    if (acted) event.preventDefault()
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
