import { aheadOf, draftItem, type Desk } from "../desk"
import { aheadShort, aheadWords } from "../model/when"
import { button, icon, make } from "./make"

export interface TitleParts {
  readonly desk: Desk
  readonly opens: () => void
  readonly pick: (workflowId: string) => void
  readonly create: () => void
}

export function openTitle({ desk, opens, pick, create }: TitleParts) {
  const name = make("span")
  const press = button("", () => show(!isOpen), "name")
  press.append(name, icon("down"))
  press.setAttribute("aria-haspopup", "dialog")
  press.setAttribute("aria-expanded", "false")
  const next = make("small", { className: "next" })
  const list = make("div", { className: "list" })
  const add = button("", () => leave(create), "new")
  add.append(icon("plus"), "New workflow")
  const menu = make(
    "div",
    { className: "pop menu off", inert: true, label: "Workflows" },
    list,
    add,
  )
  menu.setAttribute("role", "dialog")
  const title = make("div", { className: "title" }, press, next, menu)
  let isOpen = false
  let listed = ""

  function leave(act: () => void) {
    show(false)
    act()
  }

  function show(on: boolean) {
    if (on === isOpen) return
    if (on) opens()
    const hadFocus = menu.contains(document.activeElement)
    isOpen = on
    press.setAttribute("aria-expanded", String(on))
    menu.classList.toggle("off", !on)
    menu.inert = !on
    if (on) {
      const current = list.querySelector<HTMLElement>("[aria-current]")
      current?.scrollIntoView({ block: "nearest" })
      ;(current ?? add).focus({ preventScroll: true })
    } else if (hadFocus) press.focus({ preventScroll: true })
  }

  function fill() {
    const { items, opened } = desk.state()
    const isKept = items.some(({ workflowId }) => workflowId === opened?.workflowId)
    const all = opened && !isKept ? [draftItem(opened), ...items] : items
    const now = JSON.stringify([
      opened?.workflowId,
      all.map((item) => [item.workflowId, item.name, aheadWords(item)]),
    ])
    if (now === listed) return
    listed = now
    const { of } = (document.activeElement as HTMLElement | null)?.dataset ?? {}
    const hadFocus = list.contains(document.activeElement)
    list.replaceChildren(
      ...all.map((item) => {
        const { workflowId, off } = item
        const isCurrent = workflowId === opened?.workflowId
        const when = make("small", {}, aheadWords(item) || "When you press Run")
        when.classList.toggle("bad", off !== undefined)
        const made = button("", () => leave(() => pick(workflowId)), "")
        made.append(make("span", {}, item.name), when)
        if (isCurrent) {
          made.setAttribute("aria-current", "true")
          made.append(icon("check"))
        }
        made.dataset.of = workflowId
        return made
      }),
    )
    if (!hadFocus) return
    const rows = Array.from(list.querySelectorAll("button"))
    const same = rows.find((row) => row.dataset.of === of)
    ;(same ?? add).focus({ preventScroll: true })
  }

  menu.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    if (step === undefined) return
    event.preventDefault()
    const rows = Array.from(menu.querySelectorAll("button"))
    const at = rows.findIndex((row) => row === document.activeElement)
    rows[(at + step + rows.length) % rows.length]?.focus()
  })
  title.addEventListener("focusout", ({ relatedTarget }) => {
    if (relatedTarget instanceof Node && !title.contains(relatedTarget)) show(false)
  })
  document.addEventListener("pointerdown", ({ target }) => {
    if (target instanceof Node && !title.contains(target)) show(false)
  })
  window.addEventListener("blur", () => show(false))

  return {
    title,
    isOpen: () => isOpen,
    close: () => show(false),
    show() {
      const { opened } = desk.state()
      title.hidden = !opened
      if (!opened) return show(false)
      name.textContent = opened.form.name
      press.title = opened.form.name
      const ahead = aheadOf(desk.state())
      next.textContent = ahead ? aheadShort(ahead) : ""
      next.title = ahead ? aheadWords(ahead) : ""
      next.classList.toggle("bad", ahead?.off !== undefined)
      fill()
    },
  }
}
