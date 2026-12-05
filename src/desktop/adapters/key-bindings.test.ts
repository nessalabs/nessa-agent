// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { useKeyBindings } from "./key-bindings"

const platform = vi.hoisted(() => ({ mac: true }))
vi.mock("./platform", () => ({
  get isMac() {
    return platform.mac
  },
}))

const bindings = [{ chord: { code: "KeyN", command: true }, command: "new" }] as const

async function mounted(run: (command: "new", event: KeyboardEvent) => void) {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  function Bound() {
    useKeyBindings(bindings, run)
    return null
  }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await React.act(async () => root.render(React.createElement(Bound)))
  return async () => {
    await React.act(async () => root.unmount())
    host.remove()
  }
}

it.each([true, false])(
  "consumes an owned chord when the action is available: %s",
  async (available) => {
    const applied: string[] = []
    const run = vi.fn((command: "new", event: KeyboardEvent) => {
      expect(event.defaultPrevented).toBe(true)
      if (!available) return false
      applied.push(command)
    })
    const close = await mounted(run)
    try {
      const event = new KeyboardEvent("keydown", {
        code: "KeyN",
        metaKey: true,
        cancelable: true,
      })
      window.dispatchEvent(event)
      expect(event.defaultPrevented).toBe(true)
      expect(run).toHaveBeenCalledTimes(1)
      expect(applied).toEqual(available ? ["new"] : [])
    } finally {
      await close()
    }
  },
)

it("leaves an unbound key to its existing owner", async () => {
  const run = vi.fn()
  const close = await mounted(run)
  try {
    const event = new KeyboardEvent("keydown", {
      code: "KeyX",
      metaKey: true,
      cancelable: true,
    })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(false)
    expect(run).not.toHaveBeenCalled()
  } finally {
    await close()
  }
})

it("retains key ownership when its command throws, and reports the original error", async () => {
  const failure = new Error("command failed")
  const observed: unknown[] = []
  const onError = (event: ErrorEvent) => {
    observed.push(event.error)
    event.preventDefault()
  }
  window.addEventListener("error", onError)
  const close = await mounted(() => {
    throw failure
  })
  try {
    const event = new KeyboardEvent("keydown", {
      code: "KeyN",
      metaKey: true,
      cancelable: true,
    })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    expect(observed).toEqual([failure])
  } finally {
    window.removeEventListener("error", onError)
    await close()
  }
})

it("a page's keys hear a chord first and the window's never see one it took", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const chord = [{ chord: { code: "KeyW", command: true }, command: "close" }] as const
  for (const pageTakes of [true, false]) {
    const heard: string[] = []
    function Window() {
      useKeyBindings(chord, () => {
        heard.push("window")
      })
      return null
    }
    function Page() {
      useKeyBindings(
        chord,
        () => {
          heard.push("page")
          return pageTakes ? undefined : false
        },
        { over: true },
      )
      return null
    }
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    await React.act(async () => root.render(React.createElement(Window)))
    await React.act(async () =>
      root.render(
        React.createElement(React.Fragment, null, [
          React.createElement(Window, { key: "w" }),
          React.createElement(Page, { key: "p" }),
        ]),
      ),
    )
    try {
      const event = new KeyboardEvent("keydown", {
        code: "KeyW",
        metaKey: true,
        cancelable: true,
      })
      window.dispatchEvent(event)
      expect(heard).toEqual(pageTakes ? ["page"] : ["page", "window"])
      expect(event.defaultPrevented).toBe(true)
    } finally {
      await React.act(async () => root.unmount())
      host.remove()
    }
  }
})

it("off a Mac, a chord that types a character with AltGr in a field is left to it", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const chord = [
    { chord: { code: "KeyW", command: true, alt: true }, command: "close" },
  ] as const
  for (const mac of [false, true]) {
    const heard: string[] = []
    function Page() {
      useKeyBindings(chord, () => void heard.push("page"), { over: true })
      return null
    }
    const host = document.createElement("div")
    const field = document.createElement("input")
    document.body.append(host, field)
    try {
      platform.mac = mac
      const root = createRoot(host)
      await React.act(async () => root.render(React.createElement(Page)))
      const press = (target: EventTarget, key: string) => {
        const event = new KeyboardEvent("keydown", {
          code: "KeyW",
          key,
          [mac ? "metaKey" : "ctrlKey"]: true,
          altKey: true,
          modifierAltGraph: true,
          bubbles: true,
          cancelable: true,
        } as KeyboardEventInit)
        target.dispatchEvent(event)
        return event.defaultPrevented
      }
      expect(press(field, "|")).toBe(mac)
      expect(press(field, "w")).toBe(true)
      expect(press(window, "|")).toBe(true)
      expect(heard).toEqual(mac ? ["page", "page", "page"] : ["page", "page"])
      await React.act(async () => root.unmount())
    } finally {
      platform.mac = true
      host.remove()
      field.remove()
    }
  }
})

it("a page whose key throws still keeps the event from the window's keys", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const chord = [{ chord: { code: "KeyW", command: true }, command: "close" }] as const
  const heard: string[] = []
  const onError = (event: ErrorEvent) => event.preventDefault()
  window.addEventListener("error", onError)
  function Both() {
    useKeyBindings(chord, () => {
      heard.push("window")
    })
    useKeyBindings(
      chord,
      () => {
        heard.push("page")
        throw new Error("page key failed")
      },
      { over: true },
    )
    return null
  }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await React.act(async () => root.render(React.createElement(Both)))
  try {
    window.dispatchEvent(
      new KeyboardEvent("keydown", { code: "KeyW", metaKey: true, cancelable: true }),
    )
    expect(heard).toEqual(["page"])
  } finally {
    window.removeEventListener("error", onError)
    await React.act(async () => root.unmount())
    host.remove()
  }
})
