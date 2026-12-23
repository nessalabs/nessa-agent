// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { ClipboardProvider } from "../../../conversation"
import { createToasts } from "../application/toasts"
import { Toaster, ToastsProvider } from "./toaster"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
}

afterEach(() => {
  document.body.replaceChildren()
})

async function mount() {
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  const host = document.createElement("div")
  document.body.append(host)
  await act(async () =>
    createRoot(host).render(
      <ClipboardProvider write={async () => {}}>
        <ToastsProvider toasts={toasts}>
          <Toaster />
        </ToastsProvider>
      </ClipboardProvider>,
    ),
  )
  return { toasts, host }
}

it("[TOAST-005|test|shown-held-and-closed] draws nothing until a failure, holds while focused, and closes from its badge", async () => {
  const { toasts, host } = await mount()
  expect(host.querySelector("[data-toasts]")).toBeNull()
  await act(async () => toasts.raise({ key: "k", title: "Couldn’t add devbox" }))
  expect(host.querySelector("[data-toast]")?.textContent).toContain("Couldn’t add devbox")
  const close = host.querySelector<HTMLButtonElement>("[data-toast-action='close']")
  await act(async () => close?.focus())
  expect(toasts.state().holds).toContain("focus")
  await act(async () => close?.click())
  expect(host.querySelector("[data-toasts]")).toBeNull()
  expect(toasts.state().holds).toEqual([])
})

it("[TOAST-005|test|keyboard-close-of-one] closing one of two cards from the keyboard lets the other count down", async () => {
  const { toasts, host } = await mount()
  await act(async () => toasts.raise({ key: "a", title: "Couldn’t add a" }))
  await act(async () => toasts.raise({ key: "b", title: "Couldn’t add b" }))
  const front = host.querySelector<HTMLButtonElement>(
    `[data-toast="${toasts.state().toasts[1]?.id}"] [data-toast-action='close']`,
  )
  await act(async () => front?.focus())
  expect(toasts.state().holds).toEqual(["focus"])
  await act(async () => front?.click())
  expect(host.querySelectorAll("[data-toast]")).toHaveLength(1)
  expect(toasts.state().holds).toEqual([])
})

it("[TOAST-005|test|hidden-window-holds] holds every countdown while the window is hidden", async () => {
  const { toasts } = await mount()
  const visibility = Object.getOwnPropertyDescriptor(
    Document.prototype,
    "visibilityState",
  )
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => "hidden",
  })
  await act(async () => document.dispatchEvent(new Event("visibilitychange")))
  expect(toasts.state().holds).toEqual(["hidden"])
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => "visible",
  })
  await act(async () => document.dispatchEvent(new Event("visibilitychange")))
  expect(toasts.state().holds).toEqual([])
  if (visibility) delete (document as { visibilityState?: unknown }).visibilityState
})

it("renders an action button when offered, runs it on click, and dismisses the toast", async () => {
  const { toasts, host } = await mount()
  let ran = 0
  await act(async () =>
    toasts.raise({
      key: "terminal-open:folder-missing",
      title: "Couldn’t open a terminal",
      body: "The chat's folder is gone.",
      details: "ignored when action is shown",
      action: {
        label: "Project settings",
        run: () => {
          ran += 1
        },
      },
    }),
  )
  const next = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
  expect(next?.textContent).toBe("Project settings")
  expect(host.querySelector("[data-toast-action='copy']")).toBeNull()
  await act(async () => next?.click())
  expect(ran).toBe(1)
  expect(host.querySelector("[data-toasts]")).toBeNull()
})

it("dismisses before running the action so a synchronous re-raise on the same key stays visible", async () => {
  const { toasts, host } = await mount()
  await act(async () =>
    toasts.raise({
      key: "terminal-open:start-failed",
      title: "Couldn’t open a terminal",
      body: "First failure.",
      action: {
        label: "Try again",
        run: () => {
          toasts.raise({
            key: "terminal-open:start-failed",
            title: "Couldn’t open a terminal",
            body: "Second failure.",
          })
        },
      },
    }),
  )
  const next = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
  await act(async () => next?.click())
  const shown = host.querySelector("[data-toast]")
  expect(shown?.textContent).toContain("Second failure.")
})
