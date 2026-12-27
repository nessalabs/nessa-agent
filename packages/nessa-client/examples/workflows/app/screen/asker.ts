import type { NessaPage } from "@nessa/client"

import type { Desk } from "../desk"
import { writingWords } from "../model/words"
import { isWriting } from "../model/writing"
import { button, icon, iconButton, make } from "./make"

export interface AskerParts {
  readonly desk: Desk
  readonly nessa: Pick<NessaPage, "open" | "context" | "onContext">
  readonly named: (words: string) => string
  readonly build: () => void
}

export function openAsker({ desk, nessa, named, build }: AskerParts) {
  const typed = new Map<string, string>()
  let sending = false
  let hadFocus = false
  let of = ""

  const words = make("textarea", { rows: 1, label: "What should happen" })
  const send = iconButton("send", "Ask an agent to write it", () => void ask())
  const own = button("Build it yourself", build, "btn own")
  own.prepend(icon("plus"))
  const asker = make("div", { className: "asker" }, words, own, send)
  const says = make("p")
  says.setAttribute("role", "status")
  const chat = button("Open its chat", () => {
    const sessionId = desk.state().writing?.sessionId
    if (sessionId !== undefined)
      void nessa.open({ kind: "session", sessionId }).catch(() => {
        says.textContent = "Its chat can't be shown here."
      })
  })
  const heard = make("div", { className: "heard" }, says, chat)

  const isAlone = () =>
    nessa.context !== undefined && nessa.context.projectId === undefined
  const isFree = () =>
    !sending && nessa.context?.projectId !== undefined && !isWriting(desk.state().writing)

  const fit = () => {
    words.style.height = ""
    words.style.height = `${words.scrollHeight}px`
  }
  const canSend = () => {
    send.disabled = !isFree() || words.value.trim() === ""
  }

  async function ask() {
    canSend()
    if (send.disabled) return
    const text = words.value
    sending = true
    hadFocus = asker.contains(document.activeElement)
    canSend()
    const id = desk.state().opened?.workflowId ?? (await desk.create(named(text)))
    if (id !== undefined) {
      if (typed.get("") === text) typed.delete("")
      typed.set(id, text)
      if ((await desk.ask(text, id)) && typed.get(id) === text) typed.delete(id)
    }
    sending = false
    show()
  }

  words.addEventListener("input", () => {
    typed.set(of, words.value)
    fit()
    canSend()
  })
  words.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return
    event.preventDefault()
    if (!event.repeat) void ask()
  })
  nessa.onContext(() => {
    void desk.findWriter()
    show()
  })

  function keepFocus() {
    if (!hadFocus) return
    if (!document.hasFocus() || document.activeElement !== document.body) return
    const next = !asker.hidden ? words : !chat.hidden ? chat : undefined
    next?.focus({ preventScroll: true })
    if (next && !sending) hadFocus = false
  }

  function show(place?: HTMLElement) {
    const { opened, writing } = desk.state()
    of = opened?.workflowId ?? ""
    if (place && asker.parentElement !== place) place.append(asker, heard)
    const text = typed.get(of) ?? ""
    if (words.value !== text) words.value = text
    words.placeholder = !opened
      ? "Say when it starts and what should happen"
      : opened.form.steps.length > 1
        ? "Say what should change"
        : "When a refund is over $50, ask me first"
    own.hidden = opened !== undefined
    asker.hidden = isWriting(writing) || isAlone()
    heard.hidden = writing === undefined && !isAlone()
    heard.classList.toggle("waits", writing?.standing === "waiting")
    const now = isAlone()
      ? "Open Workflows from the sidebar to ask an agent."
      : writing && writingWords(writing)
    if (now !== undefined && says.textContent !== now) says.textContent = now
    chat.hidden = writing?.sessionId === undefined
    fit()
    canSend()
    keepFocus()
  }

  function write(text: string) {
    words.focus()
    words.select()
    document.execCommand("insertText", false, text)
    if (words.value !== text) words.value = text
    typed.set(of, text)
    fit()
    canSend()
  }

  return { show, write, isFree, isAlone }
}
