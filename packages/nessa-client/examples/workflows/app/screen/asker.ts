import type { NessaPage } from "@nessa/client"

import type { Desk } from "../desk"
import { writingWords } from "../model/words"
import { isWriting } from "../model/writing"
import { button, iconButton, make } from "./make"

export interface AskerParts {
  readonly desk: Desk
  readonly nessa: Pick<NessaPage, "open" | "context" | "onContext">
  readonly named: () => string
}

const MOST_CHARS = 8_000

export function openAsker({ desk, nessa, named }: AskerParts) {
  const typed = new Map<string, string>()
  let sending = false
  let of = ""

  const words = make("textarea", {
    rows: 1,
    maxLength: MOST_CHARS,
    label: "What should happen",
  })
  const send = iconButton("send", "Ask an agent to write it", () => void ask())
  const asker = make("div", { className: "asker" }, words, send)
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

  const fit = () => {
    words.style.height = ""
    words.style.height = `${Math.max(30, words.scrollHeight)}px`
  }
  const canSend = () => {
    send.disabled =
      sending || words.value.trim() === "" || nessa.context?.projectId === undefined
  }

  async function ask() {
    canSend()
    if (send.disabled) return
    const text = words.value
    sending = true
    canSend()
    if (!desk.state().opened) await desk.create(named())
    const { opened } = desk.state()
    const id = opened?.workflowId ?? ""
    if (opened) typed.delete("")
    typed.set(id, text)
    const isAsked = opened !== undefined && (await desk.ask(text))
    sending = false
    if (isAsked && typed.get(id) === text) typed.delete(id)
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
  nessa.onContext(canSend)

  function show(place?: HTMLElement) {
    const { opened, writing } = desk.state()
    of = opened?.workflowId ?? ""
    if (place && asker.parentElement !== place) place.append(asker, heard)
    const text = typed.get(of) ?? ""
    if (words.value !== text) words.value = text
    words.placeholder =
      (opened?.form.steps.length ?? 0) > 1
        ? "Say what should change"
        : "Say what should happen, step by step"
    asker.hidden = isWriting(writing)
    heard.hidden = writing === undefined
    if (writing) {
      const now = writingWords(writing)
      if (says.textContent !== now) says.textContent = now
    }
    chat.hidden = writing?.sessionId === undefined
    fit()
    canSend()
  }

  return { show }
}
