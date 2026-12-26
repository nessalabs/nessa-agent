// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { Agent37Status, Cloud } from "@nessa/client/internal"
import type { Agent37Gateway } from "../adapters/agent37-gateway"
import { Agent37Row } from "./agent37-row"
import { Agent37Provider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement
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
const button = (name: string) =>
  [...document.querySelectorAll("button")].find((each) => each.textContent === name)
const row = () => document.querySelector<HTMLElement>("[data-agent37-state]")
const choice = () => document.querySelector<HTMLElement>("[data-cloud-choice]")

it("connects with a key pasted in its dialog, keeps nothing of it, and disconnects", async () => {
  const calls: string[] = []
  let status: Agent37Status = { state: "disconnected" }
  let cloud: Cloud = "boat"
  const gateway: Agent37Gateway = {
    read: async () => status,
    save: async (key) => {
      calls.push(`save ${key}`)
      status = { state: "connected", template: "nessa-runtime@1" }
      return status
    },
    disconnect: async () => {
      calls.push("disconnect")
      status = { state: "disconnected" }
      cloud = "boat"
      return status
    },
    cloud: async () => ({ cloud }),
    chooseCloud: async (next) => {
      calls.push(`choose ${next}`)
      cloud = next
      return { cloud }
    },
  }
  await act(async () =>
    root.render(
      <Agent37Provider gateway={gateway}>
        <Agent37Row />
      </Agent37Provider>,
    ),
  )
  expect(row()?.dataset.agent37State).toBe("disconnected")
  expect(choice()).toBeNull()
  expect(host.querySelector("input")).toBeNull()
  await act(async () => button("Connect…")?.click())
  const field = document.querySelector<HTMLInputElement>("[data-agent37-dialog] input")
  if (!field) throw new Error("missing key field")
  expect(field.type).toBe("password")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      "  sk_live_fixture  ",
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => {
    document
      .querySelector("[data-agent37-dialog] form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
  })
  expect(calls).toEqual(["save sk_live_fixture"])
  expect(document.querySelector("[data-agent37-dialog]")).toBeNull()
  expect(row()?.dataset.agent37State).toBe("connected")
  expect(document.body.textContent).not.toContain("sk_live_fixture")
  await act(async () =>
    document
      .querySelector<HTMLButtonElement>('[data-agent37-action="disconnect"]')
      ?.click(),
  )
  expect(calls).toEqual(["save sk_live_fixture", "disconnect"])
  expect(row()?.dataset.agent37State).toBe("disconnected")
  // Which cloud a thread uses is not chosen on Agent37's own row.
  expect(choice()).toBeNull()
})

it("offers to read again, never to connect, when its status could not be read", async () => {
  let reads = 0
  const gateway: Agent37Gateway = {
    read: async () => {
      reads += 1
      if (reads === 1) throw new Error("gateway away")
      return { state: "connected", template: "nessa-runtime@1" }
    },
    save: async () => {
      throw new Error("unexpected save")
    },
    disconnect: async () => ({ state: "disconnected" }),
    cloud: async () => ({ cloud: "boat" }),
    chooseCloud: async (cloud) => ({ cloud }),
  }
  await act(async () =>
    root.render(
      <Agent37Provider gateway={gateway}>
        <Agent37Row />
      </Agent37Provider>,
    ),
  )
  expect(row()?.dataset.agent37State).toBe("unread")
  expect(button("Connect…")).toBeUndefined()
  await act(async () => button("Try again")?.click())
  expect(row()?.dataset.agent37State).toBe("connected")
})

it("stays unread without a loading line when no gateway is present", async () => {
  await act(async () =>
    root.render(
      <Agent37Provider gateway={undefined}>
        <Agent37Row />
      </Agent37Provider>,
    ),
  )
  expect(row()?.dataset.agent37State).toBe("unread")
  expect(row()?.textContent).not.toContain("Loading")
})

it("tells the page around it each state it comes to read", async () => {
  let status: Agent37Status = { state: "connected", template: "nessa-runtime@1" }
  const gateway: Agent37Gateway = {
    read: async () => status,
    save: async () => status,
    disconnect: async () => {
      status = { state: "disconnected" }
      return status
    },
    cloud: async () => ({ cloud: "boat" }),
    chooseCloud: async (cloud) => ({ cloud }),
  }
  const seen: string[] = []
  await act(async () =>
    root.render(
      <Agent37Provider gateway={gateway}>
        <Agent37Row onChange={(state) => seen.push(state)} />
      </Agent37Provider>,
    ),
  )
  await act(async () => button("Disconnect")?.click())
  expect(seen).toEqual(["connected", "disconnected"])
})

it("forgets a typed key and an old refusal once its dialog closes", async () => {
  const gateway: Agent37Gateway = {
    read: async () => ({ state: "disconnected" }),
    save: async () => {
      throw new Error("refused")
    },
    disconnect: async () => ({ state: "disconnected" }),
    cloud: async () => ({ cloud: "boat" }),
    chooseCloud: async (cloud) => ({ cloud }),
  }
  await act(async () =>
    root.render(
      <Agent37Provider gateway={gateway}>
        <Agent37Row />
      </Agent37Provider>,
    ),
  )
  const dialog = () => document.querySelector<HTMLElement>("[data-agent37-dialog]")
  await act(async () => button("Connect…")?.click())
  const field = dialog()?.querySelector("input") as HTMLInputElement
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      "sk_live_typed",
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => {
    dialog()
      ?.querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
  })
  expect(dialog()?.querySelector('[role="alert"]')).not.toBeNull()
  await act(async () =>
    dialog()
      ?.querySelector("input")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })),
  )
  expect(dialog()).toBeNull()
  await act(async () => button("Connect…")?.click())
  expect(dialog()?.querySelector("input")?.value).toBe("")
  expect(dialog()?.querySelector('[role="alert"]')).toBeNull()
})
