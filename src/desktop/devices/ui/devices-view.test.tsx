// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { LinkedDevicesGateway } from "../../settings/adapters/linked-devices-gateway"
import { LinkedDevicesProvider } from "../../settings/ui/settings-wiring"
import type { IntroducedPhone } from "../model/introduced-phones"
import type { DevicesGateway, DevicesRead } from "../adapters/devices-gateway"
import { SettingsFrame } from "../fixture/settings-frame"
import type { GatewayRegistryPort, GatewaySnapshot } from "../../workspace"
import { GatewayRegistryProvider } from "../../settings/ui/settings-wiring"
import { DevicesProvider } from "./devices-context"
import DevicesView from "./devices-view"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

beforeEach(() => {
  vi.useFakeTimers()
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
  Element.prototype.animate ??= function () {
    return { cancel() {}, finished: Promise.resolve() } as unknown as Animation
  }
})

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
})

const GB = 1024 ** 3
const listed: DevicesRead = {
  hub: {
    hostname: "Studio",
    os: "macos",
    osVersion: "26.1",
    arch: "aarch64",
    cpus: 16,
    cpuPermille: 610,
    memoryTotalBytes: 64 * GB,
    memoryUsedBytes: 20 * GB,
    diskTotalBytes: 1024 * GB,
    diskUsedBytes: 256 * GB,
  },
}

function fakeGateway(overrides: Partial<DevicesGateway> = {}) {
  const calls: string[] = []
  const gateway: DevicesGateway = {
    pollMs: 5_000,
    list: async () => (calls.push("list"), { ok: true, value: listed }),
    load: async () => ({ ok: true, value: undefined }),
    linked: async () => ({
      ok: true,
      value: [
        { credentialId: "c1", issuedAt: 1_700_000_000, access: "full" },
        { credentialId: "c2", issuedAt: 1_700_000_000, access: "outdated" },
      ],
    }),
    allow: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    alwaysAllow: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    decline: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    onWaiting: () => () => {},
    ...overrides,
  }
  return { gateway, calls }
}

const box: GatewaySnapshot = {
  gatewayId: "gw-box",
  label: "Box",
  url: "wss://box.example.com",
  isLocal: false,
  status: "connected",
  updatedAtMs: 1,
}

function fakeRegistry(): GatewayRegistryPort {
  return {
    list: () => [box],
    subscribe: () => () => {},
    add: vi.fn(async () => box),
    remove: vi.fn(async () => {}),
    rename: vi.fn(),
    reconnect: vi.fn(),
    dispose: vi.fn(),
  }
}

async function mount(
  gateway: DevicesGateway | undefined,
  registry?: GatewayRegistryPort,
  linked?: LinkedDevicesGateway,
): Promise<{ host: HTMLElement; root: Root }> {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  const view = (
    <ClockProvider now={() => 1_000_000} elapsed={() => 1_000_000}>
      <DevicesProvider gateway={gateway}>
        <LinkedDevicesProvider gateway={linked}>
          <GatewayRegistryProvider registry={registry}>
            <SettingsFrame title="Devices">
              <DevicesView />
            </SettingsFrame>
          </GatewayRegistryProvider>
        </LinkedDevicesProvider>
      </DevicesProvider>
    </ClockProvider>
  )
  await act(async () => root.render(view))
  await act(async () => {})
  return { host, root }
}

async function press(host: HTMLElement, selector: string) {
  await act(async () => (host.querySelector(selector) as HTMLElement).click())
  await act(async () => {})
}

const text = (host: HTMLElement, selector: string) =>
  host.querySelector(selector)?.textContent ?? null

it("[DEVICELIST-001|test|machines-and-phones-only] lists this Mac and each linked phone, and no cloud, team or number", async () => {
  const { host, root } = await mount(fakeGateway().gateway)
  expect(text(host, "#devices-hub-name")).toBe("Studio")
  expect(
    [...host.querySelectorAll("[data-devices-list] > *")].map((tile) =>
      tile.getAttribute("data-devices-linked"),
    ),
  ).toEqual(["c1", "c2"])
  expect(host.querySelector('[data-devices-linked="c2"]')?.textContent).toContain(
    "Set it up again",
  )
  expect(host.textContent).not.toContain("CPU")
  expect(text(host, '[data-devices-action="add"]')).toBe("Add device")
  await act(async () => root.unmount())
  expect(vi.getTimerCount()).toBe(0)
})

it("[DEVICELIST-001|test|add-offers-no-team-or-cloud] offers a phone and no team or cloud in Add device", async () => {
  const { host, root } = await mount(fakeGateway().gateway)
  await press(host, '[data-devices-action="add"]')
  expect(
    [...host.querySelectorAll("[data-devices-add]")].map((each) =>
      each.getAttribute("data-devices-add"),
    ),
  ).toEqual(["phone"])
  await press(host, '[data-devices-add="phone"]')
  expect(host.querySelector('[data-setting="linked-devices"]')).not.toBeNull()
  await press(host, '[data-devices-action="back"]')
  expect(host.querySelector('[data-devices-page="list"]')).not.toBeNull()
  await act(async () => root.unmount())
})

it("[DEVICELIST-004|test|servers-without-this-mac] still lists servers and connects one while this Mac's Nessa is away", async () => {
  const { host, root } = await mount(undefined, fakeRegistry())
  expect(host.querySelector("[data-devices-none]")).not.toBeNull()
  expect(host.querySelector('[data-gateway-row="gw-box"]')).not.toBeNull()
  await press(host, '[data-devices-action="add"]')
  expect(
    [...host.querySelectorAll("[data-devices-add]")].map((each) =>
      each.getAttribute("data-devices-add"),
    ),
  ).toEqual(["server"])
  await press(host, '[data-devices-add="server"]')
  expect(document.querySelector("[data-gateway-dialog]")).not.toBeNull()
  await act(async () => root.unmount())
})

it("[DEVICELIST-003|test|servers-without-an-answer] lists servers when this Mac's Nessa refuses to answer, and after a wait when it never does", async () => {
  const refused = await mount(
    fakeGateway({ list: async () => ({ ok: false, failure: { kind: "unanswered" } }) })
      .gateway,
    fakeRegistry(),
  )
  expect(refused.host.querySelector('[data-gateway-row="gw-box"]')).not.toBeNull()
  await act(async () => refused.root.unmount())
  const silent = await mount(
    fakeGateway({ list: () => new Promise(() => {}) }).gateway,
    fakeRegistry(),
  )
  const row = () => silent.host.querySelector('[data-gateway-row="gw-box"]')
  expect(row()).toBeNull()
  await act(async () => vi.advanceTimersByTime(3_000))
  expect(row()).not.toBeNull()
  await act(async () => silent.root.unmount())
})

it("opens the phones page from a linked phone, where it can be removed", async () => {
  const { host, root } = await mount(fakeGateway().gateway)
  await press(host, '[data-devices-linked="c1"]')
  expect(host.querySelector('[data-setting="linked-devices"]')).not.toBeNull()
  await act(async () => root.unmount())
})

it("[DEVICELIST-001|test|pages-keep-the-keyboard] puts focus on the page that opens, and back on what opened it", async () => {
  const { host, root } = await mount(fakeGateway().gateway)
  const go = async (selector: string) => {
    host.querySelector<HTMLElement>(selector)?.focus()
    await press(host, selector)
  }
  await go('[data-devices-action="add"]')
  expect(document.activeElement?.textContent).toBe("Add device")
  expect(document.activeElement?.tagName).toBe("H1")
  await go('[data-devices-add="phone"]')
  expect(document.activeElement?.textContent).toBe("Phones")
  await go('[data-devices-action="back"]')
  expect(document.activeElement?.getAttribute("data-devices-action")).toBe("add")
  await act(async () => root.unmount())
})

it("reads again every poll while open", async () => {
  const { gateway, calls } = fakeGateway()
  const { root } = await mount(gateway)
  expect(calls.filter((call) => call === "list")).toHaveLength(1)
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(calls.filter((call) => call === "list")).toHaveLength(2)
  await act(async () => root.unmount())
})

const phone: IntroducedPhone = {
  invitationId: "i",
  deviceKey: "k",
  deviceName: "Mira’s iPhone",
  platform: "iPhone",
  fingerprint: "f",
  shortFingerprint: "f",
  requestedAtMs: 1,
  expiresAtMs: 2_000_000,
}

it("[NINTRO-001|test|a-read-leaves-the-pushed-phones] a read of the devices leaves the phones the gateway pushed", async () => {
  let push: (phones: readonly IntroducedPhone[]) => void = () => {}
  const { gateway, calls } = fakeGateway({
    onWaiting: (listener) => {
      push = listener
      return () => {}
    },
  })
  const { host, root } = await mount(gateway)
  await act(async () => push([phone]))
  const reads = calls.filter((call) => call === "list").length
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(calls.filter((call) => call === "list")).toHaveLength(reads + 1)
  expect(host.textContent).toContain("Mira’s iPhone")
  await act(async () => push([]))
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(host.textContent).not.toContain("Mira’s iPhone")
  await act(async () => root.unmount())
})

it.each([
  ["unanswered", { ok: false } as const, false],
  ["answered without a listener", { ok: true, value: listed } as const, true],
  [
    "answered with a listener",
    { ok: true, value: { ...listed, listening: "0.0.0.0:47650" } } as const,
    false,
  ],
])("says linking is off only once the hub says so: %s", async (_name, answer, off) => {
  const { host, root } = await mount(
    fakeGateway({
      list: async () => answer,
      gatewayPairing: { after: () => () => {}, open: () => new Promise(() => {}) },
    }).gateway,
  )
  await act(async () =>
    (host.querySelector('[data-devices-action="add"]') as HTMLElement).click(),
  )
  await act(async () =>
    (host.querySelector('[data-devices-add="gateway"]') as HTMLElement).click(),
  )
  expect(host.querySelector('[data-gateway-linking="off"]') !== null).toBe(off)
  await act(async () => root.unmount())
})

it("[NINTRO-012|test|while-linking-is-off-there-is-no-account-choice] holds the account choice only while linking is on", async () => {
  const linked = {
    pollMs: 0,
    follow: (handler) => {
      handler({ type: "connected" })
      return () => {}
    },
    accountDevices: async () => ({ ok: true, value: "ask" }),
  } as Partial<LinkedDevicesGateway> as LinkedDevicesGateway
  for (const listening of [undefined, "0.0.0.0:47650"]) {
    const { gateway } = fakeGateway({
      list: async () => ({
        ok: true,
        value: { ...listed, ...(listening ? { listening } : {}) },
      }),
    })
    const { host, root } = await mount(gateway, undefined, linked)
    expect(host.querySelector("[data-account-devices]") !== null).toBe(
      listening !== undefined,
    )
    await act(async () => root.unmount())
  }
})
