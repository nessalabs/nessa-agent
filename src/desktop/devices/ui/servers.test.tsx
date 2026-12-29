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
import { Servers } from "./servers"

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

describe("Servers", () => {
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
    await act(async () => root.render(<Servers registry={registry} />))
    const sleep = () => press("sleep")
    await sleep()
    expect(sleepCloudBox).toHaveBeenCalledTimes(1)
    expect(host.textContent).not.toContain("Still at work")
    await sleep()
    expect(host.querySelector('[data-gateway-row="box"]')?.textContent).toContain(
      "Not now",
    )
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
    await act(async () => root.render(<Servers registry={registry} />))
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

  it("[DEVICELIST-003|test|a-server-connects-again-and-goes] lists a server by address with Reconnect and Remove, and no team, SSH host or this Mac", async () => {
    const devbox: GatewaySnapshot = {
      ...localGateway,
      gatewayId: "gw-devbox",
      label: "Devbox",
      url: "wss://devbox.example.com",
      isLocal: false,
      status: "disconnected",
    }
    const registry = stubRegistry({
      list: () => [
        localGateway,
        devbox,
        { ...devbox, gatewayId: "gw-acme", label: "Acme", isOrganization: true },
        {
          ...devbox,
          gatewayId: "gw-ssh",
          label: "build",
          sshHost: { alias: "build", registrationId: "r1" },
        },
      ],
    })
    await act(async () => root.render(<Servers registry={registry} />))
    expect(
      [...host.querySelectorAll("[data-gateway-row]")].map((row) =>
        row.getAttribute("data-gateway-row"),
      ),
    ).toEqual(["gw-devbox"])
    const choose = async (action: string) => {
      await settle()
      const more = host.querySelector<HTMLElement>("[data-gateway-row] [data-row-more]")
      await act(async () => more?.focus())
      await act(async () => {
        more?.dispatchEvent(
          new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
        )
      })
      await click(`[data-row-action="${action}"]`)
    }
    await choose("reconnect")
    expect(registry.reconnect).toHaveBeenCalledWith("gw-devbox")
    await choose("remove")
    expect(registry.remove).toHaveBeenCalledWith("gw-devbox")
  })

  it("keeps a box on the list when its gateway is also a team", async () => {
    const team: GatewaySnapshot = {
      ...localGateway,
      gatewayId: "gw-team",
      label: "Acme",
      isLocal: false,
      isOrganization: true,
      cloudBox: { boxId: studio.boxId, cloud: "boat" },
    }
    const port = await show({ items: [{ ...studio, state: "running" }] }, {}, [team])
    expect(host.querySelectorAll("[data-cloud-box]")).toHaveLength(1)
    await press("delete")
    await click('[data-row-action="confirm"]')
    expect(port.delete).toHaveBeenCalledWith(studio.boxId)
  })

  it("draws nothing while there is no server and no box", async () => {
    await show({})
    expect(host.textContent).toBe("")
  })

  it("lists machines that nobody Nessa knows has, with a link to their cloud", async () => {
    await show({ otherMachines: [{ cloud: "boat", id: "vm-old" }], unread: ["agent37"] })
    expect(host.querySelector('[data-other-machine="vm-old"]')).not.toBeNull()
    expect(host.textContent).toContain("They may cost money")
    expect(host.querySelector('a[href="https://boat.dev"]')).not.toBeNull()
    expect(host.textContent).toContain("couldn’t list your machines on Agent37")
  })
})
