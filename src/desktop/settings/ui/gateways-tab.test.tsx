// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  GatewayRegistryError,
  type CloudBox,
  type CloudBoxesPort,
  type CloudBoxListing,
  type GatewayRegistryPort,
  type GatewaySnapshot,
} from "../../workspace"
import { GatewaysTab } from "./gateways-tab"
import { SettingsHeaderPlace } from "./settings-controls"
import { GatewayRegistryProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement
let header: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  header = document.createElement("div")
  const page = document.createElement("div")
  host.append(header, page)
  root = createRoot(page)
})

afterEach(async () => {
  await act(async () => root.unmount())
  await new Promise((resolve) => setTimeout(resolve, 0))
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
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
        </GatewayRegistryProvider>,
      ),
    )
    const sleep = () => press("sleep")
    await sleep()
    expect(sleepCloudBox).toHaveBeenCalledTimes(1)
    expect(host.textContent).not.toContain("Still at work")
    await sleep()
    expect(host.querySelector('[data-gateway-row="box"]')?.textContent).toContain(
      "Not now",
    )
  })

  it("places Connect on the title line, opens a modal dialog, and submits a remote gateway", async () => {
    const add = vi.fn(async () => localGateway)
    const registry = stubRegistry({ add })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
        </GatewayRegistryProvider>,
      ),
    )

    expect(host.querySelector("[data-gateway-advanced]")).toBeNull()
    expect(host.querySelector(".settings-group > h2")).toBeNull()

    const connectBtn = host.querySelector<HTMLButtonElement>("[data-gateway-connect]")
    expect(connectBtn?.textContent).toBe("Connect")
    expect(header.contains(connectBtn)).toBe(true)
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
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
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
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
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
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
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

  const studio: CloudBox = {
    boxId: "11111111-2222-3333-4444-555555555555",
    name: "Studio",
    cloud: "boat",
    machine: "vm-1",
    state: "refused",
    refusedFor: "not_as_agreed",
    mayRun: true,
    extraMachines: [],
    lostItsLabel: false,
    onAnotherAccount: false,
  }

  async function show(
    listing: Partial<CloudBoxListing>,
    port: Partial<CloudBoxesPort> = {},
    gateways: readonly GatewaySnapshot[] = [localGateway],
  ) {
    const cloudBoxes: CloudBoxesPort = {
      list: vi.fn(async () => ({
        items: [],
        otherMachines: [],
        unread: [],
        ...listing,
      })),
      tryAgain: vi.fn(async () => {}),
      delete: vi.fn(async () => {}),
      takeOffTheList: vi.fn(async () => {}),
      ...port,
    }
    const registry = stubRegistry({ cloudBoxes, list: () => gateways, wake: vi.fn() })
    await act(async () =>
      root.render(
        <GatewayRegistryProvider registry={registry}>
          <SettingsHeaderPlace.Provider value={header}>
            <GatewaysTab />
          </SettingsHeaderPlace.Provider>
        </GatewayRegistryProvider>,
      ),
    )
    return cloudBoxes
  }

  const click = (selector: string) =>
    act(async () => document.querySelector<HTMLElement>(selector)?.click())

  const settle = () => act(async () => new Promise((resolve) => setTimeout(resolve, 0)))

  const press = async (action: string) => {
    await settle()
    const more = host.querySelector<HTMLElement>("[data-cloud-box] [data-row-more]")
    await act(async () => more?.focus())
    await act(async () => {
      more?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    await click(`[data-row-action="${action}"]`)
  }

  it("deletes a machine only after the person says so", async () => {
    const port = await show({ items: [studio] })
    await press("delete")
    expect(port.delete).not.toHaveBeenCalled()
    expect(document.querySelector("[data-row-question]")?.textContent).toContain(
      "everything on it",
    )
    await click('[data-row-action="keep"]')
    expect(port.delete).not.toHaveBeenCalled()
    await press("delete")
    await click('[data-row-action="confirm"]')
    expect(port.delete).toHaveBeenCalledWith(studio.boxId)
  })

  it("shows that a box is being worked on until the cloud answered", async () => {
    let answer = () => {}
    await show(
      { items: [studio] },
      { tryAgain: () => new Promise<void>((resolve) => (answer = resolve)) },
    )
    const working = () =>
      host.querySelector('[data-cloud-box] [role="status"][aria-label="Working"]')
    await press("tryAgain")
    expect(working()).not.toBeNull()
    await act(async () => answer())
    await settle()
    expect(working()).toBeNull()
  })

  it("keeps focus on a row's only button while it works, and asks once", async () => {
    const takeOffTheList = vi.fn(() => new Promise<void>(() => {}))
    await show({ items: [{ ...studio, onAnotherAccount: true }] }, { takeOffTheList })
    await settle()
    const button = host.querySelector<HTMLElement>('[data-row-action="takeOff"]')
    await act(async () => button?.focus())
    await click('[data-row-action="takeOff"]')
    await click('[data-row-action="takeOff"]')
    expect(takeOffTheList).toHaveBeenCalledTimes(1)
    expect(document.activeElement).toBe(button)
    expect(button?.getAttribute("aria-disabled")).toBe("true")
  })

  it("shows a box this window has no connection to, and tries it again", async () => {
    const port = await show({ items: [studio] })
    const row = host.querySelector(`[data-cloud-box="${studio.boxId}"]`)
    expect(row?.textContent).toContain("may hold your work")
    expect(row?.textContent).toContain("May still run")
    expect(host.textContent).toContain("Machines cost money while they run.")
    await press("tryAgain")
    expect(port.tryAgain).toHaveBeenCalledWith(studio)
    expect(port.list).toHaveBeenCalledTimes(2)
  })

  it("keeps what a machine costs beside a failure", async () => {
    await show(
      { items: [studio] },
      { delete: vi.fn(async () => Promise.reject(new Error("lost"))) },
    )
    await press("delete")
    await click('[data-row-action="confirm"]')
    await settle()
    const row = host.querySelector("[data-cloud-box]")?.textContent
    expect(row).toContain("Something may have changed")
    expect(row).toContain("May still run")
  })

  it("says on the row what the cloud refused", async () => {
    await show(
      { items: [studio] },
      {
        delete: vi.fn(async () => {
          throw Object.assign(new Error("refused"), { refusal: "box_in_use" })
        }),
      },
    )
    await press("delete")
    await click('[data-row-action="confirm"]')
    expect(host.querySelector("[data-cloud-box]")?.textContent).toContain(
      "A project starts its new chats here.",
    )
  })

  it("says of a lost answer that something may have changed", async () => {
    await show(
      { items: [studio] },
      {
        delete: vi.fn(async () => {
          throw new Error("socket closed")
        }),
      },
    )
    await press("delete")
    await click('[data-row-action="confirm"]')
    expect(host.querySelector("[data-cloud-box]")?.textContent).toContain(
      "Something may have changed",
    )
  })

  it("never shows a list that wasn't read as no boxes", async () => {
    await show(
      {},
      {
        list: vi.fn(async () => {
          throw Object.assign(new Error("refused"), {
            refusal: "unavailable",
          })
        }),
      },
    )
    expect(host.textContent).toContain("Nessa couldn’t read your Cloud Boxes.")
    expect(host.textContent).toContain("may cost money")
  })

  it("says nothing of boxes where this Nessa has none", async () => {
    await show(
      {},
      {
        list: vi.fn(async () => {
          throw Object.assign(new Error("refused"), {
            refusal: "box_provider_not_connected",
          })
        }),
      },
    )
    expect(host.textContent).not.toContain("Cloud Boxes. Some")
  })

  it("takes a box of an account that isn't connected off the list", async () => {
    const port = await show({ items: [{ ...studio, onAnotherAccount: true }] })
    await press("takeOff")
    expect(port.takeOffTheList).toHaveBeenCalledWith(studio.boxId)
    expect(port.delete).not.toHaveBeenCalled()
  })

  it("shows a connected box once, with what its cloud says of it", async () => {
    await show(
      { items: [{ ...studio, state: "running", extraMachines: ["vm-9"] }] },
      {},
      [
        localGateway,
        {
          gatewayId: "gw-studio",
          label: "Studio",
          url: "wss://studio.example.com",
          status: "connected",
          isLocal: false,
          cloudBox: { boxId: studio.boxId, cloud: "boat" },
          updatedAtMs: 1,
        },
      ],
    )
    const rows = host.querySelectorAll("[data-cloud-box]")
    expect(rows).toHaveLength(1)
    expect(rows[0].textContent).toContain("vm-9")
  })

  it("lists machines that nobody Nessa knows has, with a link to their cloud", async () => {
    await show({ otherMachines: [{ cloud: "boat", id: "vm-old" }], unread: ["agent37"] })
    expect(host.querySelector('[data-other-machine="vm-old"]')).not.toBeNull()
    expect(host.textContent).toContain("These may cost money")
    expect(host.querySelector('a[href="https://boat.dev"]')).not.toBeNull()
    expect(host.textContent).toContain("couldn’t list your machines on Agent37")
  })
})
