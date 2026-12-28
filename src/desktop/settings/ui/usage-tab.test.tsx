// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { configureStore } from "@reduxjs/toolkit"
import { afterEach, beforeEach, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { ClockProvider } from "../../../clock"
import { changeFeatures } from "../../app-mode"
import type { LimitChange, Limits, UsageSummary } from "../../usage"
import { stubPopover } from "../../usage/ui/popover-stub"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { TeamsProvider } from "./teams-context"
import { TeamsTab } from "./teams-tab"
import { UsageTab } from "./usage-tab"

let root: Root
let host: HTMLDivElement
let restore: () => void
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  localStorage.removeItem("nessa.desktop.app-mode")
  changeFeatures({ kind: "mode", mode: "advanced" })
  changeFeatures({ kind: "feature", id: "teams", on: true })
  restore = stubPopover()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  restore()
  localStorage.removeItem("nessa.desktop.app-mode")
})

const now = () => Date.UTC(2026, 11, 6, 9)
const elapsed = () => 0
const dollars = (amount: number) => amount * 1_000_000

const teams = {
  list: async () => ({
    revision: 1,
    teams: [
      { groupId: "org", parentId: null, name: "Nessa Labs", memberCount: 2 },
      { groupId: "design", parentId: "org", name: "Design", memberCount: 1 },
    ],
  }),
  people: async () => [
    { principalId: "mira", membershipId: "m-mira", name: "Mira", revision: 1 },
  ],
  membership: async () => "gateway" as const,
  profiles: async () => ({ revision: 1, profiles: [], models: [] }),
  modelKeys: async () => ({ revision: 1, keys: [], fallsBackToOrganization: false }),
} as unknown as TeamsGateway

function summaryOf(cost: number): UsageSummary {
  return {
    total: { costMicros: dollars(cost), chats: 1, created: 1, closed: 0 },
    rows: [
      {
        subject: { kind: "team", id: "design" },
        costMicros: dollars(cost),
        chats: 1,
        created: 1,
        closed: 0,
      },
    ],
    complete: true,
  }
}

function gateway(over: Partial<UsageGateway> = {}): UsageGateway {
  return {
    limits: async () => ({ revision: 4, limits: [] }),
    change: async (revision) => revision + 1,
    summary: async () => summaryOf(10),
    days: async (days) => days.map((day) => ({ day, costMicros: 0 })),
    ...over,
  }
}

const store = configureStore({
  reducer: () => ({ workspace: { channels: [], sessions: {}, catalogs: {} } }),
})

async function show(usage: UsageGateway, Tab = UsageTab, from: TeamsGateway = teams) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={now} elapsed={elapsed}>
          <TeamsProvider gateway={from} usage={usage}>
            <Tab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(async () => {})
}

async function pick(trigger: string, label: string) {
  const button = host.querySelector<HTMLButtonElement>(trigger)
  if (!button) throw new Error(`missing ${trigger}`)
  await act(async () => {
    button.focus()
    button.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const option = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]'),
  ].find((each) => each.textContent === label)
  if (!option) throw new Error(`missing choice ${label}`)
  await act(async () => option.click())
}

const total = () => host.querySelector("[data-usage-total]")?.textContent

it("[USAGE-004|test|older-read-dropped] an answer to an older period is not shown", async () => {
  const answers = new Map<string, (summary: UsageSummary) => void>()
  await show(
    gateway({
      summary: (window) =>
        new Promise((resolve) => {
          answers.set(window.from, resolve)
        }),
    }),
  )
  await pick("[data-usage-window]", "Last month")
  await act(async () => answers.get("2026-11-01")?.(summaryOf(30)))
  expect(total()).toBe("$30.00")
  await act(async () => answers.get("2026-12-01")?.(summaryOf(10)))
  expect(total()).toBe("$30.00")
  expect(host.querySelector("[data-usage-window]")?.textContent).toBe("Last month")
})

it("[USAGE-002|test|rereads-after-refusal] a refused change shows the reason and reads the limits again", async () => {
  let reads = 0
  const sent: [number, LimitChange][] = []
  const first: Limits = { revision: 4, limits: [] }
  const second: Limits = { revision: 9, limits: [] }
  await show(
    gateway({
      limits: async () => (reads++ === 0 ? first : second),
      change: async (revision, change) => {
        sent.push([revision, change])
        if (sent.length === 1) throw new NessaRpcError("revision_moved", "moved")
        return revision + 1
      },
    }),
  )
  const cell = host.querySelector<HTMLButtonElement>(
    '[data-usage-row="design"] [data-cost-limit]',
  )
  await act(async () => cell?.click())
  const editor = document.querySelector("[data-usage-editor]")
  const input = editor?.querySelector<HTMLInputElement>("input")
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  await act(async () => {
    setter?.call(input, "25")
    input?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  const save = () =>
    [...(editor?.querySelectorAll("button") ?? [])].find(
      (each) => each.textContent === "Save",
    )
  await act(async () => save()?.click())
  await act(async () => {})
  expect(editor?.textContent).toContain("Limits changed just now. Try again.")
  expect(input?.value).toBe("25")
  expect(reads).toBe(2)
  await act(async () => save()?.click())
  await act(async () => {})
  expect(sent.map(([revision]) => revision)).toEqual([4, 9])
})

it("[USAGE-006|test|member-sees-no-amounts] a member is told only an admin sees usage, and a team page has no cost limit", async () => {
  const refuse = async (): Promise<never> => {
    throw new NessaRpcError("not_allowed", "admins only")
  }
  const member = gateway({ limits: refuse, summary: refuse, days: refuse })
  await show(member)
  expect(host.textContent).toBe("Only an admin of this organization sees usage.")
  await act(async () => root.render(null))
  await show(member, TeamsTab)
  const design = [...host.querySelectorAll<HTMLElement>(".teams-row-main, button")].find(
    (each) => each.textContent?.includes("Design"),
  )
  await act(async () => design?.click())
  await act(async () => {})
  expect(host.querySelector(".teams-title")?.textContent).toBe("Design")
  expect(host.querySelector("[data-usage-cost-limit]")).toBeNull()
  expect(host.textContent).not.toContain("Cost limit")
})

it("an admin's team page has the cost limit section", async () => {
  await show(gateway(), TeamsTab)
  const design = [...host.querySelectorAll<HTMLElement>(".teams-row-main, button")].find(
    (each) => each.textContent?.includes("Design"),
  )
  await act(async () => design?.click())
  await act(async () => {})
  expect(host.querySelector("[data-usage-cost-limit]")?.textContent).toContain("None")
})

const again = () =>
  [...host.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === "Try again",
  )

it("[USAGE-008|test|limits-read-retried] a limits read that fails offers Try again, and limits can be changed once it reads", async () => {
  let reads = 0
  await show(
    gateway({
      limits: async () => {
        if (reads++ === 0) throw new Error("store unavailable")
        return { revision: 4, limits: [] }
      },
    }),
  )
  const cap = () => host.querySelector<HTMLButtonElement>("[data-usage-cap]")
  expect(total()).toBe("$10.00")
  expect(cap()?.disabled).toBe(true)
  expect(cap()?.hasAttribute("data-unread")).toBe(true)
  expect(host.textContent).toContain("Limits couldn’t be read.")
  await act(async () => again()?.click())
  await act(async () => {})
  expect(again()).toBeUndefined()
  expect(cap()?.disabled).toBe(false)
})

it("[USAGE-008|test|team-limit-read-retried] a team page whose limits read fails offers Try again in the cost limit section", async () => {
  let reads = 0
  await show(
    gateway({
      limits: async () => {
        if (reads++ === 0) throw new Error("store unavailable")
        return { revision: 4, limits: [] }
      },
    }),
    TeamsTab,
  )
  const design = [...host.querySelectorAll<HTMLElement>(".teams-row-main, button")].find(
    (each) => each.textContent?.includes("Design"),
  )
  await act(async () => design?.click())
  await act(async () => {})
  const section = () => host.querySelector<HTMLElement>("[data-usage-cost-limit]")
  expect(section()?.textContent).toContain("Try again")
  await act(async () => section()?.querySelector("button")?.click())
  await act(async () => {})
  expect(section()?.textContent).toContain("None")
})

it("[USAGE-008|test|limits-reread-retried] limits that cannot be read again after a change are not shown as they were, and Try again reads them", async () => {
  let reads = 0
  const held: Limits = {
    revision: 4,
    limits: [
      {
        scope: { kind: "team", id: "design" },
        period: "month",
        limitMicros: dollars(400),
        spentMicros: dollars(200),
        periodEndMs: now(),
      },
    ],
  }
  await show(
    gateway({
      limits: async () => {
        reads += 1
        if (reads === 2) throw new Error("store unavailable")
        return reads === 1 ? held : { revision: 5, limits: [] }
      },
    }),
  )
  const cell = () =>
    host.querySelector<HTMLButtonElement>('[data-usage-row="design"] [data-cost-limit]')
  expect(cell()?.textContent).toBe("50%")
  await act(async () => cell()?.click())
  const remove = [
    ...(document.querySelector("[data-usage-editor]")?.querySelectorAll("button") ?? []),
  ].find((each) => each.textContent === "Remove limit")
  await act(async () => remove?.click())
  await act(async () => {})
  expect(reads).toBe(2)
  expect(cell()).toBeNull()
  expect(host.textContent).toContain("Limits couldn’t be read.")
  await act(async () => again()?.click())
  await act(async () => {})
  expect(again()).toBeUndefined()
  expect(cell()?.textContent).toBe("Set limit")
})

it("[USAGE-009|test|rows-wait-for-names] rows wait for the names, and a team that is gone is named in words", async () => {
  const id = "b5a84251-d989-49d7-a22a-cab54da343a5"
  let answer: () => void = () => {}
  const read = new Promise<void>((resolve) => {
    answer = resolve
  })
  const slow = {
    ...teams,
    people: async (group: string) => {
      await read
      return teams.people(group)
    },
  } as TeamsGateway
  const [row] = summaryOf(10).rows
  if (!row) throw new Error("no row")
  await show(
    gateway({
      summary: async () => ({
        ...summaryOf(10),
        rows: [{ ...row, subject: { kind: "team", id } }],
      }),
    }),
    UsageTab,
    slow,
  )
  expect(host.textContent).not.toContain("Deleted team")
  await act(async () => answer())
  expect(host.textContent).toContain("Deleted team")
  expect(host.textContent).not.toContain(id)
  expect(host.querySelectorAll("[data-usage-row] button")).toHaveLength(0)
})
