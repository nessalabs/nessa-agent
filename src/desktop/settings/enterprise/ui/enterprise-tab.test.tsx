// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { NessaRpcError, type EnterpriseStatusResult } from "@nessa/client/internal"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"
import { statusEvery } from "../model/enterprise-page"
import type { OrgRuleRead } from "../model/org-edit"
import { EnterpriseProvider } from "./enterprise-context"
import { EnterpriseTab } from "./enterprise-tab"

let dialogTimers = false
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
  if (dialogTimers) act(() => vi.runOnlyPendingTimers())
  dialogTimers = false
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

const leaving = (): EnterpriseStatusResult => ({
  ...served(0, true),
  organizations: [
    { organizationId: "org-nessa", name: "Nessa", state: "leaving", yours: true },
    { organizationId: "org-orbit", name: "Orbit", state: "leaving", yours: false },
  ],
})

const quietRule: OrgRuleRead = {
  revision: 3,
  chosen: false,
  rule: { listed: true, sharingOut: true, sharingIn: false },
}

async function open(
  status: () => Promise<EnterpriseStatusResult>,
  more: Partial<Omit<EnterpriseGateway, "status">> = {},
) {
  const gateway: EnterpriseGateway = {
    status: vi.fn(status),
    rule: vi.fn(async () => quietRule),
    setRule: vi.fn(async (revision: number) => revision + 1),
    leave: vi.fn(async () => {}),
    ...more,
  }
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

const click = (match: (button: HTMLButtonElement) => boolean) =>
  act(async () => {
    ;[...document.querySelectorAll("button")].find(match)?.click()
  })
const named = (label: string) => (button: HTMLButtonElement) =>
  button.textContent === label || button.getAttribute("aria-label") === label
const switches = () =>
  [...host.querySelectorAll<HTMLButtonElement>('[role="switch"]')].map((each) => [
    each.getAttribute("aria-label"),
    each.getAttribute("aria-checked"),
  ])

const menuItems = () =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].map(
    (each) => each.textContent,
  )

async function openMenu() {
  dialogTimers = true
  const trigger = document.querySelector<HTMLElement>('[aria-label="Nessa actions"]')
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
}

async function leaveFromMenu() {
  await openMenu()
  await act(async () => {
    ;[...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
      .find((each) => each.textContent === "Leave enterprise…")
      ?.click()
  })
}

async function openOwnOrganization(more: Parameters<typeof open>[1] = {}) {
  const gateway = await open(async () => served(0, true), more)
  await click((button) => button.closest('[data-organization="org-nessa"]') !== null)
  await act(async () => {})
  return gateway
}

it("[ENTORG-015|test|org-page] opens only your own organization and shows its rule as the gateway holds it", async () => {
  const gateway = await openOwnOrganization()
  expect(host.querySelector('[data-enterprise="org"]')).not.toBeNull()
  expect(text()).toContain("Nessa")
  expect(switches()).toEqual([
    ["Show in people search", "true"],
    ["Share with other organizations", "true"],
    ["Accept shares from other organizations", "false"],
  ])
  expect(gateway.rule).toHaveBeenCalledTimes(1)
  act(() => root.unmount())
  root = createRoot(host)
  await open(async () => served(0, true))
  expect(host.querySelector('[data-organization="org-orbit"] button')).toBeNull()
})

it("[ENTORG-015|test|rule-saved] saves a changed rule at the revision read, keeps it shown until a read catches up, and builds the next change on it", async () => {
  let finish: (revision: number) => void = () => undefined
  let release: (read: OrgRuleRead) => void = () => undefined
  let reads = 0
  const gateway = await openOwnOrganization({
    rule: vi.fn(() => {
      reads += 1
      return reads === 1
        ? Promise.resolve(quietRule)
        : new Promise<OrgRuleRead>((resolve) => {
            release = resolve
          })
    }),
    setRule: vi.fn(
      () =>
        new Promise<number>((resolve) => {
          finish = resolve
        }),
    ),
  })
  await click(named("Accept shares from other organizations"))
  expect(gateway.setRule).toHaveBeenCalledWith(3, {
    listed: true,
    sharingOut: true,
    sharingIn: true,
  })
  await click(named("Show in people search"))
  expect(gateway.setRule).toHaveBeenCalledTimes(1)
  await act(async () => finish(4))
  expect(switches()[2]).toEqual(["Accept shares from other organizations", "true"])
  await click(named("Show in people search"))
  expect(gateway.setRule).toHaveBeenCalledTimes(1)
  await act(async () =>
    release({
      revision: 4,
      chosen: true,
      rule: { listed: true, sharingOut: true, sharingIn: true },
    }),
  )
  await click(named("Show in people search"))
  expect(gateway.setRule).toHaveBeenLastCalledWith(4, {
    listed: false,
    sharingOut: true,
    sharingIn: true,
  })
  await act(async () => finish(5))
  await act(async () =>
    release({
      revision: 5,
      chosen: true,
      rule: { listed: false, sharingOut: true, sharingIn: true },
    }),
  )
  expect(switches()).toEqual([
    ["Show in people search", "false"],
    ["Share with other organizations", "true"],
    ["Accept shares from other organizations", "true"],
  ])
})

it("[ENTORG-015|test|rule-refused] says why a rule change was refused and reads the rule again", async () => {
  const gateway = await openOwnOrganization({
    setRule: vi.fn(async () => {
      throw new NessaRpcError("revision_conflict", "moved")
    }),
  })
  await click(named("Show in people search"))
  await act(async () => {})
  expect(text()).toContain("The rule changed just now. Try again.")
  expect(gateway.rule).toHaveBeenCalledTimes(2)
  expect(switches()[0]).toEqual(["Show in people search", "true"])
})

it("[ENTORG-015|test|leave-asked] leaves only after the confirmation, once, and reads the status again", async () => {
  const answers = [served(0, true), leaving()]
  const gateway = await open(async () => answers.shift() ?? leaving())
  await click((button) => button.closest('[data-organization="org-nessa"]') !== null)
  await act(async () => {})
  await leaveFromMenu()
  expect(gateway.leave).not.toHaveBeenCalled()
  await click(named("Cancel"))
  expect(gateway.leave).not.toHaveBeenCalled()
  await leaveFromMenu()
  await click(named("Leave"))
  await act(async () => {})
  expect(gateway.leave).toHaveBeenCalledTimes(1)
  expect(gateway.status).toHaveBeenCalledTimes(2)
  expect(host.querySelector('[data-enterprise="org"]')).toBeNull()
  expect(rows()).toEqual(["Nessa Yours Leaving", "Orbit Leaving"])
})

it("[ENTORG-015|test|leave-refused] says why the enterprise could not be left and offers it again", async () => {
  const gateway = await openOwnOrganization({
    leave: vi.fn(async () => {
      throw new NessaRpcError("enterprise_unavailable", "down")
    }),
  })
  await leaveFromMenu()
  await click(named("Leave"))
  await act(async () => {})
  expect(text()).toContain("Can’t reach the enterprise right now.")
  expect(gateway.status).toHaveBeenCalledTimes(2)
  await openMenu()
  expect(menuItems()).toContain("Leave enterprise…")
  expect(gateway.leave).toHaveBeenCalledTimes(1)
})

it("[ENTORG-015|test|leave-refused] shows the newest refusal when a refused save is followed by a refused leave", async () => {
  await openOwnOrganization({
    setRule: vi.fn(async () => {
      throw new NessaRpcError("forbidden", "no")
    }),
    leave: vi.fn(async () => {
      throw new NessaRpcError("enterprise_unavailable", "down")
    }),
  })
  await click(named("Show in people search"))
  await act(async () => {})
  expect(text()).toContain("Only an admin can change this.")
  await leaveFromMenu()
  await click(named("Leave"))
  await act(async () => {})
  expect(text()).toContain("Can’t reach the enterprise right now.")
  expect(text()).not.toContain("Only an admin can change this.")
})

it("[ENTORG-015|test|leave-refused] reads the status again only when the leave may still land", async () => {
  const gateway = await openOwnOrganization({
    leave: vi.fn(async () => {
      throw new NessaRpcError("enterprise_refused", "no")
    }),
  })
  await leaveFromMenu()
  await click(named("Leave"))
  await act(async () => {})
  expect(text()).toContain("The enterprise didn’t accept that. Try again later.")
  expect(gateway.status).toHaveBeenCalledTimes(1)
})

it("[ENTORG-015|test|rule-refused] keeps the switches off while the read after a save has failed, until Try again answers", async () => {
  let reads = 0
  const gateway = await openOwnOrganization({
    rule: vi.fn(async () => {
      reads += 1
      if (reads === 2) throw new Error("socket closed")
      return reads === 1
        ? quietRule
        : { revision: 4, chosen: true, rule: { ...quietRule.rule, sharingIn: true } }
    }),
  })
  await click(named("Accept shares from other organizations"))
  await act(async () => {})
  expect(text()).toContain("Couldn’t read the rule.")
  await click(named("Show in people search"))
  expect(gateway.setRule).toHaveBeenCalledTimes(1)
  await click(named("Try again"))
  await act(async () => {})
  await click(named("Show in people search"))
  expect(gateway.setRule).toHaveBeenLastCalledWith(4, {
    listed: false,
    sharingOut: true,
    sharingIn: true,
  })
})

it("[ENTORG-015|test|leave-refused] reads the status again when the answer to a leave was lost", async () => {
  const gateway = await openOwnOrganization({
    leave: vi.fn(async () => {
      throw new Error("socket closed")
    }),
  })
  await leaveFromMenu()
  await click(named("Leave"))
  await act(async () => {})
  expect(text()).toContain("That didn’t go through. Try again.")
  expect(gateway.status).toHaveBeenCalledTimes(2)
})
