// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { modelAccountRefusal, NessaRpcError } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { KeyChange, ModelKeys } from "../model/model-keys"
import { ModelKeysSection } from "./model-keys-section"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  document.body.innerHTML = ""
})

const flush = async () => {
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

function shown(value: ModelKeys, onChange: (change: KeyChange) => Promise<void>) {
  act(() =>
    root.render(
      <ModelKeysSection
        keys={{ kind: "read", value }}
        refusalCode={(error) => modelAccountRefusal(error)}
        onChange={onChange}
      />,
    ),
  )
}

const typeKey = (value: string) => {
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Anthropic API key"]',
  )
  if (!field) throw new Error("no key field")
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const press = (label: string) => {
  const button = [...document.querySelectorAll("button")].find(
    (each) => each.textContent === label || each.getAttribute("aria-label") === label,
  )
  if (!button) throw new Error(`no ${label} button`)
  act(() => button.click())
}

const holders = () =>
  [...host.querySelectorAll("[data-model-key]")].map((row) => [
    row.getAttribute("data-model-key"),
    row.querySelector(".teams-row-side > span")?.textContent,
  ])

describe("model keys section", () => {
  it("shows each provider with whether this team holds its key, as the gateway answered", () => {
    shown({ revision: 1, keys: ["openai"], fallsBackToOrganization: true }, vi.fn())
    expect(holders()).toEqual([
      ["anthropic", "No key"],
      ["openai", "Key added"],
    ])
    expect(host.querySelector("[data-model-keys-fallback]")).not.toBeNull()
    shown({ revision: 1, keys: [], fallsBackToOrganization: false }, vi.fn())
    expect(holders()).toEqual([
      ["anthropic", "No key"],
      ["openai", "No key"],
    ])
    expect(host.querySelector("[data-model-keys-fallback]")).toBeNull()
  })

  it("adds a key from its sheet and closes it once saved", async () => {
    const onChange = vi.fn((_: KeyChange) => Promise.resolve())
    shown({ revision: 1, keys: [], fallsBackToOrganization: false }, onChange)
    press("Add the Anthropic key")
    typeKey(" sk-ant-one ")
    press("Save")
    await flush()
    expect(onChange.mock.calls).toEqual([
      [{ kind: "set", provider: "anthropic", key: "sk-ant-one" }],
    ])
    expect(document.querySelector("[data-model-key-sheet]")).toBeNull()
  })

  it("keeps the sheet open and says the provider refused the key", async () => {
    const onChange = vi.fn(() =>
      Promise.reject(new NessaRpcError("model_key_rejected", "no")),
    )
    shown({ revision: 1, keys: [], fallsBackToOrganization: false }, onChange)
    press("Add the Anthropic key")
    typeKey("sk-ant-bad")
    press("Save")
    await flush()
    expect(
      document.querySelector("[data-model-key-sheet] .teams-refusal")?.textContent,
    ).toBe("Anthropic didn’t accept that key.")
  })

  it("removes a key the team holds", async () => {
    const onChange = vi.fn((_: KeyChange) => Promise.resolve())
    shown({ revision: 1, keys: ["anthropic"], fallsBackToOrganization: false }, onChange)
    const trigger = document.querySelector<HTMLButtonElement>(
      'button[aria-label="Actions for the Anthropic key"]',
    )
    if (!trigger) throw new Error("no key actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
      )
    })
    const remove = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Remove",
    )
    if (!remove) throw new Error("no Remove item")
    await act(async () => remove.click())
    await flush()
    expect(onChange.mock.calls).toEqual([[{ kind: "clear", provider: "anthropic" }]])
  })
})
