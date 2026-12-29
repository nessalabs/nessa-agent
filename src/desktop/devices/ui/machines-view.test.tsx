// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { GatewayRegistryProvider } from "../../settings/ui/settings-wiring"
import type { GatewayRegistryPort, GatewaySnapshot } from "../../workspace"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { DeviceMachine } from "../model/devices"
import { allowPhoneText, type IntroducedPhone } from "../model/introduced-phones"
import { DevicesProvider } from "./devices-context"
import MachinesView from "./machines-view"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const GB = 1024 ** 3
const read = (hostname: string, cpuPermille: number): DeviceMachine => ({
  hostname,
  os: "linux",
  osVersion: "24.04",
  arch: "x86_64",
  cpus: 8,
  cpuPermille,
  memoryTotalBytes: 32 * GB,
  memoryUsedBytes: 19 * GB,
  diskTotalBytes: 1024 * GB,
  diskUsedBytes: 90 * GB,
})
const local: GatewaySnapshot = {
  gatewayId: "local",
  label: "This Mac",
  url: "local",
  isLocal: true,
  status: "connected",
  updatedAtMs: 0,
}
const box: GatewaySnapshot = {
  ...local,
  gatewayId: "gw-box",
  label: "devbox",
  isLocal: false,
  sshHost: { alias: "devbox", registrationId: "r" },
}

let root: Root
let host: HTMLElement
beforeEach(() => {
  vi.useFakeTimers()
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  vi.useRealTimers()
  document.body.replaceChildren()
})

function world(start: readonly GatewaySnapshot[]) {
  let gateways = start
  const listeners = new Set<(next: readonly GatewaySnapshot[]) => void>()
  const asked: string[] = []
  const registry = {
    list: () => gateways,
    subscribe: (listener: (next: readonly GatewaySnapshot[]) => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  } as unknown as GatewayRegistryPort
  let waiting: (phones: readonly IntroducedPhone[]) => void = () => {}
  const load = vi.fn<DevicesGateway["load"]>(async (gatewayId) => {
    asked.push(gatewayId)
    return { ok: true, value: read(gatewayId, 710) }
  })
  const gateway: DevicesGateway = {
    pollMs: 5_000,
    load,
    list: async () => ({ ok: true, value: {} }),
    linked: async () => ({ ok: true, value: [] }),
    allow: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    alwaysAllow: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    decline: async () => ({ ok: false, failure: { kind: "unanswered" } }),
    onWaiting: (listener) => {
      waiting = listener
      return () => {}
    },
  }
  return {
    gateway,
    registry,
    asked,
    load,
    push: (phones: readonly IntroducedPhone[]) => waiting(phones),
    show: (next: readonly GatewaySnapshot[]) => {
      gateways = next
      listeners.forEach((listener) => listener(next))
    },
  }
}

async function mount(
  gateway: DevicesGateway | undefined,
  registry?: GatewayRegistryPort,
) {
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000_000} elapsed={() => 1_000_000}>
        <GatewayRegistryProvider registry={registry}>
          <DevicesProvider gateway={gateway}>
            <MachinesView />
          </DevicesProvider>
        </GatewayRegistryProvider>
      </ClockProvider>,
    ),
  )
}

const card = (gatewayId: string) =>
  host.querySelector<HTMLElement>(`[data-machine="${gatewayId}"]`)
const stat = (gatewayId: string, label: string) =>
  card(gatewayId)?.querySelector(`[data-machine-stat="${label}"] .machine-value`)
    ?.textContent

it("[DEVICELIST-002|test|numbers-per-machine] shows CPU, memory and disk of every connected machine, read from that machine", async () => {
  const { gateway, registry, asked } = world([local, box])
  await mount(gateway, registry)
  expect(asked).toEqual(["local", "gw-box"])
  expect(stat("gw-box", "CPU")).toBe("71%")
  expect(stat("gw-box", "Memory")).toBe("19 GB of 32 GB")
  expect(stat("local", "Disk")).toBe("90 GB of 1 TB")
})

it("[DEVICELIST-002|test|offline-machine-is-not-asked] keeps an offline machine in the list, says so, and asks it nothing", async () => {
  const { gateway, registry, asked, show } = world([
    local,
    { ...box, status: "disconnected" },
  ])
  await mount(gateway, registry)
  expect(asked).toEqual(["local"])
  expect(card("gw-box")?.dataset.machineStatus).toBe("offline")
  expect(stat("gw-box", "CPU")).toBeUndefined()
  await act(async () => show([local, box]))
  expect(stat("gw-box", "CPU")).toBe("71%")
})

it("[DEVICELIST-002|test|a-slow-machine-holds-nobody] one machine that does not answer holds back no other and is not asked twice", async () => {
  const { gateway, registry, load } = world([local, box])
  let far = 0
  load.mockImplementation(async (gatewayId) => {
    if (gatewayId === "gw-box") {
      far += 1
      return new Promise(() => {})
    }
    return { ok: true, value: read("Studio", 240) }
  })
  await mount(gateway, registry)
  expect(stat("local", "CPU")).toBe("24%")
  await act(async () => vi.advanceTimersByTimeAsync(15_000))
  expect(far).toBe(1)
  expect(load.mock.calls.filter(([id]) => id === "local").length).toBeGreaterThan(2)
})

it("[DEVICELIST-002|test|a-silent-machine-is-said] says this Mac is not answering once its gateway stops, and shows it again when it is back", async () => {
  const { gateway, registry, load } = world([local])
  await mount(gateway, registry)
  expect(stat("local", "CPU")).toBe("71%")
  load.mockResolvedValue({ ok: false })
  await act(async () => vi.advanceTimersByTimeAsync(5_000))
  expect(card("local")?.dataset.machineStatus).toBe("offline")
  expect(card("local")?.textContent).toContain("Not answering")
  expect(stat("local", "CPU")).toBeUndefined()
  load.mockResolvedValue({ ok: true, value: read("Studio", 240) })
  await act(async () => vi.advanceTimersByTimeAsync(5_000))
  expect(stat("local", "CPU")).toBe("24%")
})

it("[DEVICELIST-002|test|a-late-answer-is-dropped] drops the numbers of a machine that left, and an answer from before it left", async () => {
  const { gateway, registry, load, show } = world([local, box])
  await mount(gateway, registry)
  expect(stat("gw-box", "CPU")).toBe("71%")
  const answers: ((cpu: number) => void)[] = []
  load.mockImplementation(
    () =>
      new Promise((resolve) =>
        answers.push((cpu) => resolve({ ok: true, value: read("gw-box", cpu) })),
      ),
  )
  await act(async () => show([{ ...box, status: "reconnecting" }]))
  await act(async () => show([box]))
  expect(answers).toHaveLength(1)
  expect(stat("gw-box", "CPU")).toBeUndefined()
  await act(async () => show([{ ...box, status: "reconnecting" }]))
  await act(async () => show([box]))
  expect(answers).toHaveLength(2)
  await act(async () => answers[0]?.(100))
  expect(stat("gw-box", "CPU")).toBeUndefined()
  await act(async () => answers[1]?.(900))
  expect(stat("gw-box", "CPU")).toBe("90%")
})

const asking: IntroducedPhone = {
  invitationId: "i",
  deviceKey: "k",
  deviceName: "Mira’s iPhone",
  platform: "iPhone",
  fingerprint: "f",
  shortFingerprint: "f",
  requestedAtMs: 1,
  expiresAtMs: 2_000_000,
}

it("[NINTRO-011|test|an-unsaved-choice-stays-said-on-the-devices-page] the last waiting phone is allowed and the unsaved choice is still said", async () => {
  vi.useRealTimers()
  const { gateway, registry, push } = world([local])
  gateway.allow = async () => {
    push([])
    return {
      ok: true,
      value: { enrollment: { invitationId: "i", phase: "active", expiresAtMs: 0 } },
    }
  }
  await mount(gateway, registry)
  await act(async () => push([asking]))
  const click = (what: string) =>
    act(async () => document.querySelector<HTMLElement>(what)?.click())
  await click('[data-devices-introduced="i"]')
  await click("[data-allow-phone-always]")
  await click('[data-allow-phone-action="allow"]')
  expect(host.querySelector('[data-devices-introduced="i"]')).toBeNull()
  expect(document.querySelector("[data-allow-phone]")?.textContent).toContain(
    allowPhoneText.alwaysUnsaved,
  )
})

it("offers a phone that asks to be allowed, and Manage opens Settings", async () => {
  const { gateway, registry, push } = world([local])
  await mount(gateway, registry)
  await act(async () => push([asking]))
  expect(host.querySelector('[data-devices-introduced="i"]')).not.toBeNull()
  const opened = vi.fn()
  const stop = desktopEventBus.on("open-settings", opened)
  await act(async () =>
    host.querySelector<HTMLElement>('[data-devices-action="manage"]')?.click(),
  )
  stop()
  expect(opened).toHaveBeenCalledWith(expect.objectContaining({ tab: "devices" }))
})

it("says so when Nessa is not connected", async () => {
  await mount(undefined)
  expect(host.textContent).toContain("Nessa isn’t connected on this Mac.")
})
