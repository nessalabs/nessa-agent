import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { createToasts, ToastsProvider, type Failure } from "../../toasts"
import { CloudProvider, type CloudSources } from "../../cloud"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../cloud/adapters/in-memory/sample-cloud"
import { standInWorld, testNow } from "../../cloud/testing/stand-in-world"
import type { PublishSource } from "../application/ports"
import type { PageChange } from "../model/page-change"

export interface ShareWindow {
  readonly source: PublishSource
  readonly replace: (part: Partial<PublishSource>) => void
  readonly sent: { readonly id: string; readonly change: PageChange }[]
  readonly told: () => readonly Failure[]
  readonly setWeather: ReturnType<typeof standInWorld>["setWeather"]
  readonly passTime: () => Promise<void>
  readonly show: (tree: ReactNode) => Promise<void>
  readonly close: () => Promise<void>
}

export function shareWindow(
  sceneName: string,
  over: Partial<CloudSources> = {},
): ShareWindow {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const world = standInWorld()
  const scene = sampleCloudScene(`?cloud=${sceneName}`)
  const sources = scene && sampleCloud(scene, world.ports)
  if (!sources?.publish) throw new Error(`${sceneName} has no publishing`)
  const { publish } = sources
  const sent: { id: string; change: PageChange }[] = []
  const source = {
    ...publish,
    change: (id: string, change: PageChange) => {
      sent.push({ id, change })
      return publish.change(id, change)
    },
  } satisfies PublishSource
  const host = document.createElement("div")
  document.body.append(host)
  const root: Root = createRoot(host)
  const held = { ...sources, ...over, publish: source }
  const toasts = createToasts({ now: () => testNow, after: () => () => {} })
  let made = 0
  const newId = () => `press-${(made += 1)}`
  return {
    source,
    replace: (part) => void Object.assign(source, part),
    sent,
    told: () => toasts.state().toasts,
    setWeather: world.setWeather,
    passTime: () => act(async () => world.passTime()),
    show: (tree) =>
      act(async () =>
        root.render(
          <CloudProvider sources={held} newId={newId}>
            <ClockProvider now={() => testNow} elapsed={() => 0}>
              <ToastsProvider toasts={toasts}>{tree}</ToastsProvider>
            </ClockProvider>
          </CloudProvider>,
        ),
      ),
    close: async () => {
      await act(async () => root.unmount())
      host.remove()
      vi.unstubAllGlobals()
    },
  }
}

export const said = () => document.body.textContent ?? ""

export function named(role: string, name: string): HTMLElement {
  const found = maybe(role, name)
  if (!found) throw new Error(`No ${role} named ${name} in: ${said()}`)
  return found
}

const tags: Readonly<Record<string, string>> = {
  button: "button,[role=button]",
  textbox: "input",
  checkbox: "input[type=checkbox],[role=checkbox]",
}

export function nameOf(element: HTMLElement): string {
  const label = element.getAttribute("aria-label")
  if (label !== null) return label
  const copy = element.cloneNode(true) as HTMLElement
  for (const hidden of copy.querySelectorAll("[aria-hidden=true]")) hidden.remove()
  return copy.textContent?.trim() ?? ""
}

export function maybe(role: string, name: string): HTMLElement | undefined {
  const all = document.querySelectorAll<HTMLElement>(tags[role] ?? `[role="${role}"]`)
  return [...all].find((each) => nameOf(each) === name)
}

export function press(role: string, name: string): Promise<void> {
  const target = named(role, name)
  return act(async () => {
    if (role === "tab") {
      target.focus()
      target.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0 }))
    }
    target.click()
  })
}

export async function pick(label: string, choice: string): Promise<void> {
  const button = [...document.querySelectorAll<HTMLElement>("button")].find((each) =>
    each.getAttribute("aria-label")?.startsWith(`${label}: `),
  )
  if (!button) throw new Error(`No menu for ${label} in: ${said()}`)
  await act(async () => {
    button.focus()
    button.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const item = maybe("menuitemradio", choice) ?? named("menuitem", choice)
  await act(async () => item.click())
}

export function type(label: string, text: string): Promise<void> {
  const field = named("textbox", label)
  if (!(field instanceof HTMLInputElement)) throw new Error(`${label} takes no text`)
  return act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      text,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

export const isOff = (role: string, name: string) =>
  named(role, name).matches(":disabled,[aria-disabled=true]")
