// @vitest-environment jsdom
import { Dialog } from "@nessa-ui/react/dialog"
import { act, useRef, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { fakeSource, settle, testStore } from "../../workspace/testing"
import { sampleDictation } from "../../../dictation/fixture/sample-dictation"
import {
  DictationProvider,
  type WindowDictation,
} from "../../../dictation/ui/dictation-context"
import { SpeakButton } from "./speak-button"
import { useSpokenBox } from "./spoken-field"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

interface Around {
  readonly starts?: string
  readonly left?: () => void
  readonly sent?: (text: string) => void
  readonly about?: string
  readonly isSending?: boolean
}

function Box({
  name,
  starts = "Ship it.",
  left,
  sent,
  about,
  isSending,
}: Around & { name: string }) {
  const [text, setText] = useState(starts)
  const field = useRef<HTMLTextAreaElement>(null)
  const spoken = useSpokenBox({ name, about, text, onText: setText, field, isSending })
  return (
    <form data-box={name}>
      <textarea
        ref={field}
        value={spoken.shown}
        readOnly={spoken.isLive}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") left?.()
          if (event.key === "Enter") sent?.(text)
        }}
      />
      <SpeakButton spoken={spoken} />
      <button type="button" data-beside="">
        Remove
      </button>
    </form>
  )
}

const store = testStore(fakeSource())
async function show(
  dictation: WindowDictation,
  boxes: readonly string[],
  around: Around = {},
) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <DictationProvider dictation={dictation}>
          {boxes.map((name) => (
            <Box key={name} name={name} {...around} />
          ))}
        </DictationProvider>
      </Provider>,
    ),
  )
  await act(async () => settle(5))
}
function found<Element extends HTMLElement>(name: string, selector: string): Element {
  const element = host.querySelector<Element>(`[data-box="${name}"] ${selector}`)
  if (!element) throw new Error(`nothing is drawn as ${selector}`)
  return element
}
const field = (name = "a note") => found<HTMLTextAreaElement>(name, "textarea")
const microphone = (name = "a note") => found<HTMLButtonElement>(name, "[data-speak]")
const press = async (name?: string) => {
  await act(async () => microphone(name).click())
  await act(async () => settle(5))
}
const key = async (init: KeyboardEventInit, target: Element = field()) => {
  await act(async () => {
    target.dispatchEvent(
      new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
    )
  })
  await act(async () => settle(5))
}

it("[DICTATE-005|unit|only-with-the-model] offers no microphone before the speech model is here", async () => {
  await show(sampleDictation({ model: { kind: "missing", problem: null } }), ["a note"])
  expect(host.querySelector("[data-speak]")).toBeNull()
})

it("[DICTATE-005|unit|words-land-in-the-box] puts the words at the cursor, and Return is Done", async () => {
  await show(sampleDictation({ says: "After lunch" }), ["a note"])
  field().focus()
  field().setSelectionRange(0, 0)
  await press()
  expect(microphone().dataset.speak).toBe("listening")
  expect(field().value).toBe("After lunch Ship it.")
  expect(field().readOnly).toBe(true)
  await key({ key: "Enter" })
  expect(microphone().dataset.speak).toBe("idle")
  expect(field().value).toBe("After lunch Ship it.")
  expect(field().readOnly).toBe(false)
  expect(field().selectionStart).toBe("After lunch ".length)
})

it("[DICTATE-005|unit|escape-cancels-first] Escape cancels the speaking before it leaves the box, and undo brings the words back", async () => {
  const left = vi.fn()
  await show(sampleDictation(), ["a note"], { left })
  await press()
  await key({ key: "Escape" })
  expect(field().value).toBe("Ship it.")
  expect(left).not.toHaveBeenCalled()
  await key({ key: "z", metaKey: true })
  expect(field().value).toBe("Ship it. It is Monday, not Friday.")
  await key({ key: "Escape" })
  expect(left).toHaveBeenCalledOnce()
})

it("[DICTATE-005|unit|closing-cancels] closing the box ends the speaking", async () => {
  const dictation = sampleDictation()
  await show(dictation, ["a note", "a comment"])
  await press()
  expect(microphone("a comment").disabled).toBe(true)
  expect(microphone("a comment").getAttribute("aria-label")).toBe("Listening in a note")
  await show(dictation, ["a comment"])
  expect(dictation.controller.snapshot().phase).toBe("idle")
  expect(field("a comment").value).toBe("Ship it.")
  await press("a comment")
  expect(microphone("a comment").dataset.speak).toBe("listening")
})

async function showInDialog(around: Around, closed: () => void) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <DictationProvider dictation={sampleDictation()}>
          <Dialog open onOpenChange={closed} title="An issue">
            <Box name="a note" {...around} />
          </Dialog>
        </DictationProvider>
      </Provider>,
    ),
  )
  await act(async () => settle(5))
  const panel = document.querySelector('[role="dialog"]')
  const box = panel?.querySelector("textarea")
  const beside = panel?.querySelector("[data-beside]")
  const speak = panel?.querySelector<HTMLButtonElement>("[data-speak]")
  if (!panel || !box || !beside || !speak) throw new Error("the dialog drew no box")
  await act(async () => speak.click())
  await act(async () => settle(5))
  expect(speak.dataset.speak).toBe("listening")
  return { panel, box, beside, speak }
}

it.each(["box", "panel", "beside"] as const)(
  "[DICTATE-005|unit|escape-cancels-first] Escape on the %s cancels the speaking and leaves the window around it open",
  async (place) => {
    const closed = vi.fn()
    const { speak, ...places } = await showInDialog({}, closed)
    await key({ key: "Escape" }, places[place])
    expect(speak.dataset.speak).toBe("idle")
    await key({ key: "Escape", repeat: true }, places[place])
    expect(closed).not.toHaveBeenCalled()
    await key({ key: "Escape" }, places[place])
    expect(closed).toHaveBeenCalledWith(false)
  },
)

it.each([
  { place: "a button beside the box", tag: "button", role: null, phase: "idle" },
  { place: "another text field", tag: "input", role: null, phase: "listening" },
  { place: "an open menu", tag: "button", role: "menu", phase: "listening" },
])(
  "[DICTATE-005|unit|escape-cancels-first] Escape on $place leaves the speaking $phase",
  async ({ tag, role, phase }) => {
    const left = vi.fn()
    await show(sampleDictation(), ["a note"])
    await press()
    const around = document.createElement("div")
    if (role) around.setAttribute("role", role)
    const place = document.createElement(tag)
    around.append(place)
    around.addEventListener("keydown", left)
    host.append(around)
    await key({ key: "Escape" }, place)
    expect(microphone().dataset.speak).toBe(phase)
    expect(left).toHaveBeenCalledTimes(phase === "idle" ? 0 : 1)
    around.remove()
  },
)

it("[DICTATE-005|unit|words-land-in-the-box] Return on the window around the box is Done", async () => {
  const { panel, box, speak } = await showInDialog({}, vi.fn())
  await key({ key: "Enter" }, panel)
  expect(speak.dataset.speak).toBe("idle")
  expect(box.value).toBe("Ship it. It is Monday, not Friday.")
})

it("[DICTATE-005|unit|words-land-in-the-box] holding Return on the microphone sends nothing", async () => {
  const sent = vi.fn()
  await show(sampleDictation(), ["a note"], { sent })
  await act(async () => microphone().click())
  await key({ key: "Enter", repeat: true })
  expect(sent).not.toHaveBeenCalled()
  expect(microphone().dataset.speak).toBe("listening")
})

it.each([{}, { shiftKey: true }, { metaKey: true }, { shiftKey: true, metaKey: true }])(
  "[DICTATE-005|unit|words-land-in-the-box] Return with %o is Done, and holding it sends nothing",
  async (held) => {
    const sent = vi.fn()
    await show(sampleDictation(), ["a note"], { sent })
    await press()
    await key({ key: "Enter", ...held })
    await key({ key: "Enter", repeat: true, ...held })
    expect(microphone().dataset.speak).toBe("idle")
    expect(sent).not.toHaveBeenCalled()
    await key({ key: "Enter" })
    expect(sent).toHaveBeenCalledExactlyOnceWith("Ship it. It is Monday, not Friday.")
  },
)

it("[DICTATE-005|unit|closing-cancels] sending ends the speaking and turns the microphone off", async () => {
  const dictation = sampleDictation()
  await show(dictation, ["a note"])
  await press()
  await show(dictation, ["a note"], { isSending: true })
  expect(dictation.controller.snapshot().phase).toBe("idle")
  expect(field().value).toBe("Ship it.")
  expect(microphone().disabled).toBe(true)
})

it("[DICTATE-005|unit|closing-cancels] words for one question never land in the next", async () => {
  const dictation = sampleDictation()
  await show(dictation, ["a note"], { about: "one" })
  await press()
  await show(dictation, ["a note"], { about: "two" })
  expect(dictation.controller.snapshot().phase).toBe("idle")
  expect(field().value).toBe("Ship it.")
  await key({ key: "z", metaKey: true })
  expect(field().value).toBe("Ship it.")
})
