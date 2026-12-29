// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { LinkedDevice } from "../../model/linked-device"
import { noticeText } from "../../settings/model/linked-device-words"
import type { DevicesGateway } from "../adapters/devices-gateway"
import { allowPhoneText, type IntroducedPhone } from "../model/introduced-phones"
import { SettingsFrame } from "../fixture/settings-frame"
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

const NOW = 1_000_000

const phone: IntroducedPhone = {
  invitationId: "000102030405060708090a0b0c0d0e0f",
  deviceKey: "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
  deviceName: "Saurav’s iPhone",
  platform: "iPhone",
  fingerprint: "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
  shortFingerprint: "F98D 04C0 7851 5FD8",
  requestedAtMs: NOW - 120_000,
  expiresAtMs: NOW + 780_000,
}

const linkedPhone: LinkedDevice = {
  credentialId: "phone-credential",
  issuedAt: 1_700_000_000,
  access: "full",
}

function gatewayWith(overrides: Partial<DevicesGateway> = {}) {
  const asked: string[] = []
  let waiting: (phones: readonly IntroducedPhone[]) => void = () => {}
  let linked: readonly LinkedDevice[] = []
  const gateway: DevicesGateway = {
    pollMs: 60_000,
    list: async () => (asked.push("list"), { ok: true, value: {} }),
    load: async () => ({ ok: true, value: undefined }),
    linked: async () => ({ ok: true, value: linked }),
    allow: async (each) => {
      asked.push(`allow ${each.invitationId} ${each.deviceKey}`)
      waiting([])
      linked = [linkedPhone]
      return {
        ok: true,
        value: {
          enrollment: {
            invitationId: each.invitationId,
            phase: "active",
            expiresAtMs: 0,
          },
        },
      }
    },
    decline: async (each) => {
      asked.push(`decline ${each.invitationId}`)
      waiting([])
      return {
        ok: true,
        value: { invitationId: each.invitationId, phase: "terminal", expiresAtMs: 0 },
      }
    },
    alwaysAllow: async () => (asked.push("always"), { ok: true, value: "always" }),
    onWaiting: (listener) => {
      waiting = listener
      return () => {
        waiting = () => {}
      }
    },
    ...overrides,
  }
  return {
    gateway,
    asked,
    push: (phones: readonly IntroducedPhone[]) => waiting(phones),
  }
}

async function mount(gateway: DevicesGateway, now = NOW): Promise<Root> {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ClockProvider now={() => now} elapsed={() => now}>
        <DevicesProvider gateway={gateway}>
          <SettingsFrame title="Devices">
            <DevicesView />
          </SettingsFrame>
        </DevicesProvider>
      </ClockProvider>,
    ),
  )
  await act(async () => {})
  return root
}

const tile = () =>
  document.querySelector<HTMLElement>(`[data-devices-introduced="${phone.invitationId}"]`)
const dialog = () => document.querySelector<HTMLElement>("[data-allow-phone]")
const action = (name: string) =>
  document.querySelector<HTMLButtonElement>(`[data-allow-phone-action="${name}"]`)

async function click(element: HTMLElement | null) {
  if (!element) throw new Error("nothing to click")
  await act(async () => element.click())
  await act(async () => {})
}

it("[NINTRO-001|test|tile-appears-from-waiting-event] a pushed snapshot draws the phone first in the list, with no read", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway)
  expect(tile()).toBeNull()
  const reads = fake.asked.length
  await act(async () => fake.push([phone]))
  expect(fake.asked.length).toBe(reads)
  const first = document.querySelector("[data-devices-list]")?.firstElementChild
  expect(first?.getAttribute("data-devices-introduced")).toBe(phone.invitationId)
  expect(
    tile()?.querySelector("[data-slot=device-figure]")?.getAttribute("data-kind"),
  ).toBe("phone")
  expect(tile()?.querySelector(".devices-tile-name")?.textContent).toBe("Saurav’s iPhone")
  expect(tile()?.querySelector(".devices-dot")?.getAttribute("data-status")).toBe(
    "waiting",
  )
  expect(tile()?.textContent).toContain(allowPhoneText.requested(""))
  await act(async () => fake.push([]))
  expect(tile()).toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-002|test|allow-approves-claimed-key] Allow approves the claimed key, closes, and the phone is listed as linked", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  expect(dialog()?.textContent).toContain(allowPhoneText.title("Saurav’s iPhone"))
  expect(dialog()?.textContent).toContain(allowPhoneText.body)
  expect(dialog()?.textContent).toContain("Platform")
  expect(dialog()?.textContent).toContain("2m ago")
  expect(
    dialog()?.querySelector("[data-slot=key-fingerprint]")?.getAttribute("aria-label"),
  ).toBe("Key fingerprint F98D, 04C0, 7851, 5FD8")
  await click(action("allow"))
  expect(fake.asked).toContain(`allow ${phone.invitationId} ${phone.deviceKey}`)
  expect(dialog()).toBeNull()
  expect(tile()).toBeNull()
  expect(
    document.querySelector('[data-devices-linked="phone-credential"]'),
  ).not.toBeNull()
  await act(async () => root.unmount())
})

it("keeps the dialog open when its request leaves the waiting list and no other tile is left", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await act(async () => fake.push([]))
  expect(tile()).toBeNull()
  expect(dialog()).not.toBeNull()
  expect(document.querySelector(".devices-section")?.contains(dialog())).toBe(false)
  await act(async () => root.unmount())
})

const always = () =>
  document.querySelector<HTMLElement>("[data-allow-phone] [role=switch]")

it("[NINTRO-011|test|always-allow-is-saved-after-the-phone-is-allowed] Always allow is off at first, and saved only after this phone was allowed", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  expect(always()?.getAttribute("aria-checked")).toBe("false")
  await click(always())
  expect(fake.asked).not.toContain("always")
  await click(action("allow"))
  expect(fake.asked.filter((each) => /^(allow|always)/.test(each))).toEqual([
    `allow ${phone.invitationId} ${phone.deviceKey}`,
    "always",
  ])
  expect(dialog()).toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-011|test|a-refused-phone-saves-no-choice] a refused Allow and a Decline save no choice", async () => {
  const fake = gatewayWith({
    allow: async () => ({ ok: false, failure: { kind: "ineligible" } }),
  })
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await click(always())
  await click(action("allow"))
  expect(dialog()?.getAttribute("data-allow-phone-state")).toBe("failed")
  await click(action("decline"))
  expect(fake.asked).not.toContain("always")
  await act(async () => root.unmount())
})

it("[NINTRO-011|test|a-choice-that-was-not-saved-is-said] a choice that was not saved is said, with the phone allowed", async () => {
  const fake = gatewayWith({
    alwaysAllow: async () => ({ ok: false, failure: { kind: "auditUnavailable" } }),
  })
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await click(always())
  await click(action("allow"))
  expect(dialog()?.textContent).toContain(allowPhoneText.alwaysUnsaved)
  expect(dialog()?.textContent).toContain(allowPhoneText.allowedTitle(phone.deviceName))
  expect(dialog()?.textContent).not.toContain(allowPhoneText.check)
  expect(action("allow")).toBeNull()
  expect(action("decline")).toBeNull()
  await click(action("close"))
  expect(dialog()).toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-003|test|decline-denies] Decline denies the request and the tile goes", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await click(action("decline"))
  expect(fake.asked).toContain(`decline ${phone.invitationId}`)
  expect(fake.asked.some((each) => each.startsWith("allow"))).toBe(false)
  expect(dialog()).toBeNull()
  expect(tile()).toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-004|test|expired-offers-no-allow] past its deadline on the injected clock, the request says it expired and offers no Allow", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway, phone.expiresAtMs)
  await act(async () => fake.push([phone]))
  await click(tile())
  expect(dialog()?.getAttribute("data-allow-phone-state")).toBe("expired")
  expect(dialog()?.textContent).toContain(allowPhoneText.expired)
  expect(action("allow")).toBeNull()
  expect(action("decline")).not.toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-004|test|failure-maps-through-sentence-table] a refused Allow is said with the pairing sentence, and the dialog stays", async () => {
  const fake = gatewayWith({
    allow: async () => ({ ok: false, failure: { kind: "ineligible" } }),
  })
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await click(action("allow"))
  expect(dialog()?.getAttribute("data-allow-phone-state")).toBe("failed")
  expect(document.querySelector("[data-allow-phone-said]")?.textContent).toBe(
    noticeText.ineligible,
  )
  expect(action("allow")?.disabled).toBe(false)
  await act(async () => root.unmount())
})

it("says Allowing… and rests both buttons while the Allow is out", async () => {
  let answer: () => void = () => {}
  const fake = gatewayWith({
    allow: () =>
      new Promise((resolve) => {
        answer = () => resolve({ ok: false, failure: { kind: "busy" } })
      }),
  })
  const root = await mount(fake.gateway)
  await act(async () => fake.push([phone]))
  await click(tile())
  await click(action("allow"))
  expect(dialog()?.getAttribute("data-allow-phone-state")).toBe("allowing")
  expect(document.querySelector("[data-allow-phone-said]")?.textContent).toBe(
    allowPhoneText.allowing,
  )
  expect(action("allow")?.disabled).toBe(true)
  expect(action("decline")?.disabled).toBe(true)
  await act(async () => answer())
  expect(document.querySelector("[data-allow-phone-said]")?.textContent).toBe(
    noticeText.busy,
  )
  await act(async () => root.unmount())
})
