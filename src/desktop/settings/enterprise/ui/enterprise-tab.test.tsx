// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { NessaRpcError, type EnterpriseStatusResult } from "@nessa/client"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"
import { statusEvery } from "../model/enterprise-page"
import { EnterpriseProvider } from "./enterprise-context"
import { EnterpriseTab } from "./enterprise-tab"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  expect(vi.getTimerCount()).toBe(0)
  vi.useRealTimers()
})

const served = (ageMs: number, fresh: boolean): EnterpriseStatusResult => ({
  enterpriseId: "ent-acme",
  name: "Acme Group",
  ofOne: false,
  role: null,
  organizations: [
    { organizationId: "org-nessa", name: "Nessa", state: "joined", yours: true },
    { organizationId: "org-orbit", name: "Orbit", state: "leaving", yours: false },
  ],
  complete: true,
  view: { revision: 7, issuedAtMs: 0, ageMs, maxAgeMs: 600_000, fresh },
})

const ofOne: EnterpriseStatusResult = {
  enterpriseId: "ent-nessa",
  name: "Nessa",
  ofOne: true,
  role: "admin",
  organizations: [
    { organizationId: "org-nessa", name: "Nessa", state: "joined", yours: true },
  ],
  complete: true,
  view: { revision: 1, issuedAtMs: 0, ageMs: 0, maxAgeMs: 600_000, fresh: true },
}

async function open(status: () => Promise<EnterpriseStatusResult>) {
  const gateway: EnterpriseGateway = { status: vi.fn(status) }
  await act(async () =>
    root.render(
      <EnterpriseProvider gateway={gateway}>
        <EnterpriseTab />
      </EnterpriseProvider>,
    ),
  )
  await act(async () => {})
  return gateway
}

const text = () => host.textContent ?? ""
const rows = () =>
  [...host.querySelectorAll("[data-organization]")].map((row) =>
    [
      row.querySelector(".teams-row-name"),
      ...row.querySelectorAll(".teams-row-side > span"),
    ]
      .map((part) => part?.textContent)
      .join(" "),
  )

it("[ENTORG-015|test|of-one-page] shows an organization alone as just this organization, named by the gateway", async () => {
  await open(async () => ofOne)
  expect(host.querySelector("h2")?.textContent).toBe("Nessa")
  expect(text()).toContain("Just this organization")
  expect(rows()).toEqual([])
})

it("[ENTORG-015|test|served-page] lists the enterprise's organizations as the gateway answers them, with the view's age", async () => {
  await open(async () => served(2 * 60_000 + 10, true))
  expect(host.querySelector("h2")?.textContent).toBe("Acme Group")
  expect(text()).toContain("Updated 2 min ago")
  expect(rows()).toEqual(["Nessa Yours", "Orbit Leaving"])
})

it("[ENTORG-015|test|view-too-old] says sharing is paused when the gateway calls the view too old", async () => {
  await open(async () => served(14 * 60_000, false))
  expect(text()).toContain("Sharing paused, not updated for 14 min")
})

it("[ENTORG-015|test|reads-again] reads the status again each minute while open, and stops once closed", async () => {
  const answers = [served(0, true), served(60_000, true)]
  const gateway = await open(async () => answers.shift() ?? served(120_000, true))
  expect(text()).toContain("Updated just now")
  await act(async () => vi.advanceTimersByTime(statusEvery))
  await act(async () => {})
  expect(gateway.status).toHaveBeenCalledTimes(2)
  expect(text()).toContain("Updated 1 min ago")
})

it("[ENTORG-015|test|reads-again] keeps one read at a time, and waits a minute after the first read settles", async () => {
  let settle: (value: EnterpriseStatusResult) => void = () => undefined
  const gateway = await open(
    () =>
      new Promise<EnterpriseStatusResult>((resolve) => {
        settle = resolve
      }),
  )
  for (const state of ["hidden", "visible"] as const) {
    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      value: state,
    })
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"))
    })
  }
  expect(gateway.status).toHaveBeenCalledTimes(1)
  await act(async () => vi.advanceTimersByTime(statusEvery / 2))
  await act(async () => settle(served(0, true)))
  await act(async () => vi.advanceTimersByTime(statusEvery / 2 + 1_000))
  expect(gateway.status).toHaveBeenCalledTimes(1)
  await act(async () => vi.advanceTimersByTime(statusEvery / 2))
  expect(gateway.status).toHaveBeenCalledTimes(2)
  await act(async () => settle(served(0, true)))
})

it("[ENTORG-015|test|reads-again] Try again joins the poll: no second read while one is pending, and the minute counts from it", async () => {
  let settle: (value: EnterpriseStatusResult) => void = () => undefined
  let calls = 0
  const gateway = await open(() => {
    calls += 1
    if (calls === 1)
      return Promise.reject(new NessaRpcError("enterprise_unavailable", "no view yet"))
    return new Promise<EnterpriseStatusResult>((resolve) => {
      settle = resolve
    })
  })
  const again = () =>
    [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "Try again",
    )
  await act(async () => vi.advanceTimersByTime(statusEvery / 2))
  await act(async () => again()?.click())
  expect(gateway.status).toHaveBeenCalledTimes(2)
  await act(async () => again()?.click())
  await act(async () => vi.advanceTimersByTime(statusEvery / 2 + 1_000))
  expect(gateway.status).toHaveBeenCalledTimes(2)
  await act(async () => settle(ofOne))
  expect(text()).toContain("Just this organization")
  await act(async () => vi.advanceTimersByTime(statusEvery - 1))
  expect(gateway.status).toHaveBeenCalledTimes(2)
  await act(async () => vi.advanceTimersByTime(1))
  expect(gateway.status).toHaveBeenCalledTimes(3)
  await act(async () => settle(ofOne))
})

it("[ENTORG-015|test|refusals] says a gateway without an organization link is in no enterprise, and offers to try again before the first view", async () => {
  await open(async () => {
    throw new NessaRpcError("enterprise_not_configured", "no link")
  })
  expect(text()).toContain("This gateway isn’t set up for an enterprise yet.")
  act(() => root.unmount())
  root = createRoot(host)
  let calls = 0
  await open(async () => {
    calls += 1
    if (calls === 1) throw new NessaRpcError("enterprise_unavailable", "no view yet")
    return ofOne
  })
  expect(text()).toContain("Can’t reach the enterprise right now.")
  const again = [...host.querySelectorAll("button")].find(
    (button) => button.textContent === "Try again",
  )
  await act(async () => again?.click())
  await act(async () => {})
  expect(text()).toContain("Just this organization")
})

it("[ENTORG-015|test|stale-kept] keeps the last answer when a later read fails, and says so", async () => {
  let calls = 0
  await open(async () => {
    calls += 1
    if (calls === 1) return served(0, true)
    throw new Error("socket closed")
  })
  await act(async () => vi.advanceTimersByTime(statusEvery))
  await act(async () => {})
  expect(rows()).toEqual(["Nessa Yours", "Orbit Leaving"])
  expect(text()).toContain("Couldn’t check for changes.")
})
