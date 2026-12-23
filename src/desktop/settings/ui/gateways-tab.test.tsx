// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  GatewayRegistryError,
  type GatewayRegistryPort,
  type GatewaySnapshot,
} from "../../workspace"
import { GatewaysTab } from "./gateways-tab"
import { GatewayRegistryProvider } from "./settings-wiring"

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

const localGateway: GatewaySnapshot = {
  gatewayId: "local",
  label: "This Mac",
  url: "ws://127.0.0.1:7420",
  status: "connected",
  isLocal: true,
  updatedAtMs: 1_700_000_000_000,
}

function stubRegistry(overrides: Partial<GatewayRegistryPort> = {}): GatewayRegistryPort {
  return {
    list: () => [localGateway],
    subscribe: () => () => {},
    add: vi.fn(async () => localGateway),
    remove: vi.fn(async () => {}),
    rename: vi.fn(),
    reconnect: vi.fn(),
    dispose: vi.fn(),
    ...overrides,
  }
}

function inputFor(dialog: Element | null, labelText: string): HTMLInputElement | null {
  if (!dialog) return null
  const label = [...dialog.querySelectorAll("label")].find(
    (node) => node.textContent?.trim() === labelText,
  )
  const id = label?.getAttribute("for")
  return id ? dialog.querySelector<HTMLInputElement>(`#${CSS.escape(id)}`) : null
}

function setInput(input: HTMLInputElement | null, value: string) {
  expect(input).not.toBeNull()
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  setter?.call(input, value)
  input?.dispatchEvent(new Event("input", { bubbles: true }))
}

describe("GatewaysTab", () => {
  it("leaves a cloud's answer to the box's own row, and says anything else once", async () => {
    const box: GatewaySnapshot = {
      ...localGateway,
      gatewayId: "box",
      label: "Box",
      isLocal: false,
      cloudBox: { boxId: "22222222-3333-4444-5555-666666666666", cloud: "boat" },
    }
    const sleepCloudBox = vi
      .fn(async () => {})
      .mockRejectedValueOnce(new GatewayRegistryError("said-on-row", "Still at work"))
      .mockRejectedValueOnce(new GatewayRegistryError("offline", "Not now"))
    const registry = stubRegistry({ list: () => [box], sleepCloudBox })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <GatewaysTab />
        </GatewayRegistryProvider>,
      ),
    )
    const sleep = () =>
      act(async () =>
        [...host.querySelectorAll("button")]
          .find((button) => button.textContent === "Sleep")
          ?.click(),
      )
    await sleep()
    expect(sleepCloudBox).toHaveBeenCalledTimes(1)
    expect(host.textContent).not.toContain("Still at work")
    await sleep()
    expect(host.textContent).toContain("Not now")
  })

  it("places Connect at the top, opens a modal dialog, and submits a remote gateway", async () => {
    const add = vi.fn(async () => localGateway)
    const registry = stubRegistry({ add })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <GatewaysTab />
        </GatewayRegistryProvider>,
      ),
    )

    expect(host.querySelector("[data-gateway-advanced]")).toBeNull()
    expect(host.querySelector(".settings-group > h2")).toBeNull()

    const connectBtn = host.querySelector<HTMLButtonElement>("[data-gateway-connect]")
    expect(connectBtn?.textContent).toBe("Connect")
    await act(async () => connectBtn?.click())

    const dialog = document.querySelector("[data-gateway-dialog]")
    expect(dialog).not.toBeNull()
    const submit = dialog?.querySelector<HTMLButtonElement>("[data-gateway-submit]")
    expect(submit?.disabled).toBe(true)

    await act(async () => {
      setInput(inputFor(dialog, "Name"), "Devbox")
      setInput(inputFor(dialog, "Address"), "wss://box.example.com")
      setInput(inputFor(dialog, "Credential"), "tok_123")
    })

    expect(submit?.disabled).toBe(false)
    await act(async () => submit?.click())

    expect(add).toHaveBeenCalledWith(
      expect.objectContaining({
        label: "Devbox",
        url: "wss://box.example.com",
        credential: "tok_123",
        wanted: expect.any(Function),
      }),
    )
    expect(document.querySelector("[data-gateway-dialog]")).toBeNull()
  })

  it("shows connection errors inside the modal and keeps it open", async () => {
    const add = vi.fn(async () => {
      throw new Error("Handshake refused")
    })
    const registry = stubRegistry({ add })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <GatewaysTab />
        </GatewayRegistryProvider>,
      ),
    )

    await act(async () =>
      host.querySelector<HTMLButtonElement>("[data-gateway-connect]")?.click(),
    )
    const dialog = document.querySelector("[data-gateway-dialog]")
    await act(async () => {
      setInput(inputFor(dialog, "Name"), "Devbox")
      setInput(inputFor(dialog, "Address"), "box.example.com")
      setInput(inputFor(dialog, "Credential"), "bad")
    })
    await act(async () => {
      dialog
        ?.querySelector<HTMLFormElement>("[data-gateway-add]")
        ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
    })

    expect(add).toHaveBeenCalledTimes(1)
    expect(document.querySelector("[data-gateway-dialog]")).not.toBeNull()
    expect(document.querySelector('[role="alert"]')?.textContent).toContain(
      "Handshake refused",
    )
  })

  it("clears draft fields and credentials when cancelled and reopened", async () => {
    const registry = stubRegistry()
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <GatewaysTab />
        </GatewayRegistryProvider>,
      ),
    )

    await act(async () =>
      host.querySelector<HTMLButtonElement>("[data-gateway-connect]")?.click(),
    )
    const dialog = document.querySelector("[data-gateway-dialog]")
    await act(async () => {
      setInput(inputFor(dialog, "Name"), "Temp")
      setInput(inputFor(dialog, "Address"), "wss://temp.example.com")
      setInput(inputFor(dialog, "Credential"), "secret-token")
    })

    const cancel = [...(dialog?.querySelectorAll("button") ?? [])].find(
      (btn) => btn.textContent?.trim() === "Cancel",
    )
    await act(async () => cancel?.click())
    expect(document.querySelector("[data-gateway-dialog]")).toBeNull()

    await act(async () =>
      host.querySelector<HTMLButtonElement>("[data-gateway-connect]")?.click(),
    )
    const reopened = document.querySelector("[data-gateway-dialog]")
    expect(inputFor(reopened, "Name")?.value).toBe("")
    expect(inputFor(reopened, "Address")?.value).toBe("")
    expect(inputFor(reopened, "Credential")?.value).toBe("")
  })

  it("blocks concurrent double-submit and cancels wanted() on unmount", async () => {
    let resolveAdd!: (snapshot: GatewaySnapshot) => void
    let wantedRef: (() => boolean) | undefined
    const add = vi.fn(
      (input: { wanted?: () => boolean }) =>
        new Promise<GatewaySnapshot>((resolve) => {
          wantedRef = input.wanted
          resolveAdd = resolve
        }),
    )
    const registry = stubRegistry({ add })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <GatewaysTab />
        </GatewayRegistryProvider>,
      ),
    )

    await act(async () =>
      host.querySelector<HTMLButtonElement>("[data-gateway-connect]")?.click(),
    )
    const dialog = document.querySelector("[data-gateway-dialog]")
    await act(async () => {
      setInput(inputFor(dialog, "Name"), "Devbox")
      setInput(inputFor(dialog, "Address"), "wss://box.example.com")
      setInput(inputFor(dialog, "Credential"), "tok_123")
    })

    const form = dialog?.querySelector<HTMLFormElement>("[data-gateway-add]")
    await act(async () => {
      form?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
      form?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
    })
    expect(add).toHaveBeenCalledTimes(1)
    expect(wantedRef?.()).toBe(true)

    await act(async () => root.unmount())
    expect(wantedRef?.()).toBe(false)
    await act(async () => resolveAdd(localGateway))
  })
})
