// @vitest-environment jsdom
import { act, useRef, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { fakeSource, settle, testStore } from "../../workspace/testing"
import { sampleDictation } from "../fixture/sample-dictation"
import { DictationProvider, type WindowDictation } from "./dictation-context"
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

function Box({ name, starts, left }: { name: string; starts: string; left: () => void }) {
  const [text, setText] = useState(starts)
  const field = useRef<HTMLTextAreaElement>(null)
  const spoken = useSpokenBox({ name, text, onText: setText, field })
  return (
    <form data-box={name}>
      <textarea
        ref={field}
        value={spoken.shown}
        readOnly={spoken.isLive}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (spoken.onKeyDown(event)) return
          if (event.key === "Escape") left()
        }}
      />
      <SpeakButton spoken={spoken} />
    </form>
  )
}

const store = testStore(fakeSource())
async function show(
  dictation: WindowDictation,
  boxes: readonly string[],
  { starts = "Ship it.", left = vi.fn() }: { starts?: string; left?: () => void } = {},
) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <DictationProvider dictation={dictation}>
          {boxes.map((name) => (
            <Box key={name} name={name} starts={starts} left={left} />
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
const key = async (init: KeyboardEventInit) => {
  await act(async () => {
    field().dispatchEvent(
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
