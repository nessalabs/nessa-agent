// @vitest-environment jsdom
import { act, useState, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { stepOn, type StepEvent } from "../model/secret-step"
import type { SecretStep } from "../model/secret-step"
import { SecretStepPanel } from "./secret-step-panel"
import { VaultPicker } from "./vault-picker"

const found = (value: string, name: string) => ({
  value,
  name,
  service: undefined,
  at: [],
})

let root: Root | undefined
const host = document.createElement("div")
document.body.append(host)
const show = (what: ReactNode) =>
  act(() => {
    root = createRoot(host)
    root.render(what)
  })
Element.prototype.scrollIntoView ??= () => {}
afterEach(() => act(() => root?.unmount()))

const alert = () => host.querySelector('[role="alert"]')

function typeIn(field: HTMLInputElement, value: string) {
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  act(() => {
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

function Step({ first }: { first: SecretStep }) {
  const [step, setStep] = useState(first)
  const tell = (event: StepEvent) => setStep((now) => stepOn(now, event).step)
  if (step.at === "closed") return null
  return step.at === "picking" ? (
    <VaultPicker step={step} tell={tell} />
  ) : (
    <SecretStepPanel step={step} tell={tell} />
  )
}

it("[NAMEDSECRET-003|test|typing-after-a-refusal] stays in the name that was refused", () => {
  const { step } = stepOn({ at: "closed", attempt: 0 }, {
    type: "send",
    text: "both",
    found: [found("k".repeat(30), "ONE"), found("q".repeat(30), "2_BAD")],
    names: [],
  } as StepEvent)
  show(<Step first={step} />)
  act(() => host.querySelector<HTMLElement>('[type="submit"]')?.click())
  const second = host.querySelector<HTMLInputElement>('[data-secret-row="1"]')
  expect(alert()).not.toBeNull()
  expect(document.activeElement).toBe(second)
  if (second) typeIn(second, "f")
  expect(alert()).toBeNull()
  expect(document.activeElement).toBe(second)
  expect(second?.selectionStart).toBe(second?.value.length)
})

it("[NAMEDSECRET-013|test|enter-picks] Enter in the message picks before the message hears it", () => {
  const heard: string[] = []
  const list = {
    at: "picking",
    attempt: 1,
    text: "@v",
    word: { from: 0, to: 2, query: "v" },
    locked: false,
    saved: [],
  } as const
  show(
    <div onKeyDownCapture={(event) => heard.push(event.key)}>
      <Step first={list} />
      <textarea data-composer-field="" />
    </div>,
  )
  act(() => {
    host
      .querySelector("textarea")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  expect(heard).toEqual([])
  expect(host.querySelector("[data-secret-key]")).not.toBeNull()
})

it("[NAMEDSECRET-015|test|nothing-fits] leaves the keys to the message when nothing fits, and hears Escape", () => {
  const heard: string[] = []
  const told: StepEvent[] = []
  const press = (key: string) =>
    act(() => {
      host
        .querySelector("textarea")
        ?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
    })
  const list = {
    at: "picking",
    attempt: 1,
    text: "@john",
    word: { from: 0, to: 5, query: "john" },
    locked: false,
    saved: [{ name: "GROQ_API_KEY", lastFour: "abcd", keptIn: "vault" }],
  } as const
  show(
    <div onKeyDown={(event) => heard.push(event.key)}>
      <VaultPicker step={list} tell={(event) => told.push(event)} />
      <textarea data-composer-field="" />
    </div>,
  )
  expect(host.querySelector("[data-secret-step]")).toBeNull()
  press("Enter")
  expect(told).toEqual([])
  press("Escape")
  expect(told).toEqual([{ type: "back" }])
  expect(heard).toEqual(["Enter", "Escape"])
})
