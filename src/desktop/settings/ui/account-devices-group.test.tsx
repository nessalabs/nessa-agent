// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { AccountDevices } from "../model/account-devices"
import { noticeText } from "../model/linked-device-words"
import type { Outcome } from "../model/linked-devices"
import { AccountDevicesGroup } from "./account-devices-group"
import { LinkedDevicesProvider } from "./settings-wiring"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const row = () => host.querySelector("[data-account-devices]")
const toggle = () => row()?.querySelector<HTMLButtonElement>("[role=switch]")

function gatewayOf(
  save: (devices: AccountDevices) => Promise<Outcome<AccountDevices>>,
  read: () => AccountDevices = () => "ask",
) {
  return {
    pollMs: 0,
    follow: (handler) => {
      handler({ type: "connected" })
      return () => {}
    },
    accountDevices: async () => ({ ok: true, value: read() }),
    setAccountDevices: save,
  } as Partial<LinkedDevicesGateway> as LinkedDevicesGateway
}

const show = (gateway: LinkedDevicesGateway, changes = 0) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <LinkedDevicesProvider gateway={gateway}>
          <AccountDevicesGroup changes={changes} />
        </LinkedDevicesProvider>
      </ClockProvider>,
    ),
  )

it("[NINTRO-012|test|the-account-choice-is-read-and-saved] the choice is read, saved and drawn", async () => {
  const chosen: AccountDevices[] = []
  await show(
    gatewayOf(async (value) => {
      chosen.push(value)
      return { ok: true, value }
    }),
  )
  expect(row()?.getAttribute("data-account-devices")).toBe("ask")
  await act(async () => toggle()?.click())
  expect(row()?.getAttribute("data-account-devices")).toBe("always")
  await act(async () => toggle()?.click())
  expect(chosen).toEqual(["always", "ask"])
  expect(toggle()?.getAttribute("aria-checked")).toBe("false")
})

it("[NINTRO-012|test|a-read-from-before-a-save-changes-nothing] a read asked before a save and answered after it changes nothing", async () => {
  const late: ((outcome: Outcome<AccountDevices>) => void)[] = []
  const gateway = gatewayOf(async (value) => ({ ok: true, value }))
  await show(gateway)
  gateway.accountDevices = () => new Promise((answer) => late.push(answer))
  await show(gateway, 1)
  await act(async () => toggle()?.click())
  await act(async () => late[0]?.({ ok: true, value: "ask" }))
  expect(late).toHaveLength(1)
  expect(toggle()?.getAttribute("aria-checked")).toBe("true")
})

it("[NINTRO-012|test|a-read-right-after-a-save-counts] a read asked as a save is answered counts, before the window draws again", async () => {
  let refuse = () => {}
  let reconnect = () => {}
  let saved: AccountDevices = "ask"
  const gateway: LinkedDevicesGateway = {
    ...gatewayOf(
      () =>
        new Promise((answer) => {
          refuse = () => answer({ ok: false, failure: { kind: "unavailable" } })
        }),
      () => saved,
    ),
    follow: (handler) => {
      reconnect = () => handler({ type: "connected" })
      reconnect()
      return () => {}
    },
  }
  await show(gateway)
  await act(async () => toggle()?.click())
  saved = "always"
  await act(async () => {
    refuse()
    await Promise.resolve()
    await Promise.resolve()
    reconnect()
  })
  expect(toggle()?.getAttribute("aria-checked")).toBe("true")
})

it("[NINTRO-012|test|a-refused-account-choice-goes-back] a refused choice goes back and says why", async () => {
  await show(
    gatewayOf(async () => ({ ok: false, failure: { kind: "auditUnavailable" } })),
  )
  await act(async () => toggle()?.click())
  expect(toggle()?.getAttribute("aria-checked")).toBe("false")
  expect(row()?.textContent).toContain(noticeText.auditUnavailable)
})

it("[NINTRO-012|test|a-choice-saved-by-the-dialog-is-read-again] a choice saved elsewhere is read again", async () => {
  let saved: AccountDevices = "ask"
  const gateway = gatewayOf(
    async (value) => ({ ok: true, value }),
    () => saved,
  )
  await show(gateway)
  saved = "always"
  await show(gateway, 1)
  expect(toggle()?.getAttribute("aria-checked")).toBe("true")
})

it("[NINTRO-012|test|a-choice-that-cannot-be-read-says-why] a choice that cannot be read says why, until it can", async () => {
  const gateway = gatewayOf(async (value) => ({ ok: true, value }))
  const unread: LinkedDevicesGateway = {
    ...gateway,
    accountDevices: async () => ({ ok: false, failure: { kind: "unavailable" } }),
  }
  await show(unread)
  expect(row()?.textContent).toContain(noticeText.unavailable)
  expect(toggle()?.disabled).toBe(true)
  await show(gateway)
  expect(row()?.textContent).not.toContain(noticeText.unavailable)
  expect(toggle()?.disabled).toBe(false)
})
