// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { DevicesGateway } from "../adapters/devices-gateway"
import { allowPhoneText, type IntroducedPhone } from "../model/introduced-phones"
import { DevicesProvider } from "./devices-context"
import { PhoneRequestNotices } from "./phone-request-notices"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

beforeEach(() => {
  vi.useFakeTimers()
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
})

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
})

const NOW = 1_000_000

const phoneNamed = (invitationId: string, deviceName: string): IntroducedPhone => ({
  invitationId,
  deviceKey: `${invitationId}-key`,
  deviceName,
  platform: "iPhone",
  fingerprint: "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
  shortFingerprint: "F98D 04C0 7851 5FD8",
  requestedAtMs: NOW - 120_000,
  expiresAtMs: NOW + 780_000,
})

const phone = phoneNamed("aa", "Saurav’s iPhone")

function gatewayWith() {
  const asked: string[] = []
  const listeners = new Set<(phones: readonly IntroducedPhone[]) => void>()
  const gateway: DevicesGateway = {
    pollMs: 60_000,
    list: async () => ({ ok: true, value: {} }),
    load: async () => ({ ok: true, value: undefined }),
    linked: async () => ({ ok: true, value: [] }),
    allow: async (each) => {
      asked.push(`allow ${each.invitationId} ${each.deviceKey}`)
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
    alwaysAllow: async () => (asked.push("always"), { ok: true, value: "always" }),
    decline: async (each) => {
      asked.push(`decline ${each.invitationId}`)
      return {
        ok: true,
        value: { invitationId: each.invitationId, phase: "terminal", expiresAtMs: 0 },
      }
    },
    onWaiting: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
  return {
    gateway,
    asked,
    push: (phones: readonly IntroducedPhone[]) =>
      listeners.forEach((listener) => listener(phones)),
  }
}

const draw = (
  root: Root,
  gateway: DevicesGateway,
  clock: { now: number },
  covered = false,
) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => clock.now} elapsed={() => clock.now}>
        <DevicesProvider gateway={gateway}>
          <PhoneRequestNotices covered={covered} surface="window" />
        </DevicesProvider>
      </ClockProvider>,
    ),
  )

async function mount(gateway: DevicesGateway, clock: { now: number }): Promise<Root> {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await draw(root, gateway, clock)
  return root
}

const notices = () =>
  [...document.querySelectorAll<HTMLElement>("[data-phone-request]")].map(
    (each) => each.querySelector(".phone-request-title")?.textContent,
  )
const notice = (id = phone.invitationId) =>
  document.querySelector<HTMLElement>(`[data-phone-request="${id}"]`)
const noticeAction = (name: string, id = phone.invitationId) =>
  notice(id)?.querySelector<HTMLButtonElement>(`[data-phone-request-action="${name}"]`) ??
  null
const dialog = () => document.querySelector<HTMLElement>("[data-allow-phone]")
const dialogAction = (name: string) =>
  document.querySelector<HTMLButtonElement>(`[data-allow-phone-action="${name}"]`)

async function click(element: HTMLElement | null) {
  if (!element) throw new Error("nothing to click")
  await act(async () => element.click())
  await act(async () => {})
}

it("[NINTRO-009|test|notice-opens-review] a new request is said in the window, and Review opens the Allow dialog for that phone", async () => {
  const fake = gatewayWith()
  const root = await mount(fake.gateway, { now: NOW })
  expect(notices()).toEqual([])
  await act(async () => fake.push([phone]))
  expect(notices()).toEqual([allowPhoneText.notice("Saurav’s iPhone")])
  expect(notice()?.textContent).toContain(allowPhoneText.noticeBody)
  expect(noticeAction("review")?.textContent).toBe(allowPhoneText.review)
  expect(noticeAction("dismiss")?.getAttribute("aria-label")).toBe(allowPhoneText.dismiss)
  expect(
    document.querySelector("[data-phone-requests]")?.getAttribute("data-surface"),
  ).toBe("window")
  await click(noticeAction("review"))
  expect(dialog()?.getAttribute("data-allow-phone")).toBe(phone.invitationId)
  expect(dialog()?.closest("[data-phone-requests]")).not.toBeNull()
  expect(
    dialog()?.querySelector("[data-slot=key-fingerprint]")?.getAttribute("aria-label"),
  ).toBe("Key fingerprint F98D, 04C0, 7851, 5FD8")
  await click(dialogAction("allow"))
  expect(fake.asked).toEqual([`allow ${phone.invitationId} ${phone.deviceKey}`])
  expect(dialog()).toBeNull()
  expect(notice()).toBeNull()
  await act(async () => root.unmount())
})

it("[NINTRO-009|test|notice-goes-when-closed] a card goes when its request is declined, dismissed, expires, or leaves the snapshot", async () => {
  const fake = gatewayWith()
  const clock = { now: NOW }
  const root = await mount(fake.gateway, clock)
  const declined = phoneNamed("bb", "Kitchen iPhone")
  const dismissed = phoneNamed("cc", "Work iPhone")
  const expiring = { ...phoneNamed("dd", "Old iPhone"), expiresAtMs: NOW + 5_000 }
  const withdrawn = phoneNamed("ee", "Spare iPhone")
  await act(async () => fake.push([declined, dismissed, expiring, withdrawn]))
  expect(notices()).toHaveLength(4)

  await click(noticeAction("review", "bb"))
  await click(dialogAction("decline"))
  expect(fake.asked).toEqual(["decline bb"])
  expect(notice("bb")).toBeNull()

  await click(noticeAction("dismiss", "cc"))
  expect(notice("cc")).toBeNull()
  await act(async () => fake.push([dismissed, expiring, withdrawn]))
  expect(notice("cc")).toBeNull()

  clock.now = expiring.expiresAtMs
  await act(async () => vi.advanceTimersByTime(1_000))
  expect(notice("dd")).toBeNull()

  expect(notice("ee")).not.toBeNull()
  await act(async () => fake.push([dismissed]))
  expect(notices()).toEqual([])
  await act(async () => root.unmount())
})

it("[NINTRO-009|test|dismissed-stays-dismissed-after-reconnecting] a dismissed request is not said again once the window has connected again", async () => {
  const fake = gatewayWith()
  const clock = { now: NOW }
  const root = await mount(fake.gateway, clock)
  const other = phoneNamed("bb", "Kitchen iPhone")
  await act(async () => fake.push([phone, other]))
  await click(noticeAction("dismiss"))
  expect(notices()).toEqual([allowPhoneText.notice("Kitchen iPhone")])
  await draw(root, fake.gateway, clock, true)
  expect(notices()).toEqual([])
  await draw(root, fake.gateway, clock)
  await act(async () => fake.push([phone, other]))
  expect(notices()).toEqual([allowPhoneText.notice("Kitchen iPhone")])
  await act(async () => root.unmount())
})
