// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { changeFeatures } from "../../app-mode"
import { ClockProvider } from "../../../clock"
import { testStore } from "../../workspace/testing"
import type { Limits } from "../../usage"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { TeamsProvider } from "./teams-context"
import { SettingsHost } from "./settings-view"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, {
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
  })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true })
  localStorage.removeItem("nessa.desktop.app-mode")
  changeFeatures({ kind: "mode", mode: "advanced" })
  changeFeatures({ kind: "feature", id: "teams", on: true })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  localStorage.removeItem("nessa.desktop.app-mode")
})

const teams = {
  list: async () => ({
    revision: 1,
    teams: [{ id: "org", parentId: null, name: "Nessa Labs", memberCount: 1 }],
  }),
  people: async () => [],
  membership: async () => "gateway" as const,
  profiles: async () => ({ revision: 1, profiles: [], models: [] }),
  invited: async () => ({ managed: false, reason: "local" as const }),
} as unknown as TeamsGateway

function usage(limits: () => Promise<Limits>): UsageGateway {
  return {
    limits,
    change: async (revision) => revision + 1,
    summary: async () => ({
      total: { costMicros: 0, chats: 0, created: 0, closed: 0 },
      rows: [],
      complete: true,
    }),
    days: async (days) => days.map((day) => ({ day, costMicros: 0 })),
  }
}

async function openTeams(gateway: UsageGateway) {
  await act(async () =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <TeamsProvider gateway={teams} usage={gateway}>
            <SettingsHost hostKind="browser" browserSurface open onClose={() => {}} />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(async () => {})
  const scope = document.querySelector<HTMLButtonElement>(
    '.settings-scope[data-scope="teams"]',
  )
  await act(async () => scope?.click())
  await act(async () => {})
}

const navNames = () =>
  [...document.querySelectorAll(".settings-nav-item:not(.settings-result)")].map((item) =>
    item.textContent?.trim(),
  )

async function search(query: string) {
  const field = document.querySelector<HTMLInputElement>(".settings input")
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  await act(async () => {
    setter?.call(field, query)
    field?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  return document.querySelector(".settings")?.textContent ?? ""
}

it("[USAGE-006|test|member-sees-no-tab] a person the gateway refuses sees no Usage and limits page and cannot search for it", async () => {
  await openTeams(
    usage(async () => {
      throw new NessaRpcError("not_allowed", "admins only")
    }),
  )
  expect(navNames()).toEqual(["People", "Teams", "Organization"])
  expect(await search("usage")).not.toContain("Usage and limits")
})

it("[USAGE-006|test|admin-sees-tab] an admin sees the page once the gateway answers, and when the read fails for another reason", async () => {
  const waiting: ((limits: Limits) => void)[] = []
  await openTeams(
    usage(
      () =>
        new Promise((resolve) => {
          waiting.push(resolve)
        }),
    ),
  )
  expect(navNames()).toEqual(["People", "Teams", "Organization"])
  await act(async () => waiting.forEach((answer) => answer({ revision: 1, limits: [] })))
  expect(navNames()).toEqual(["People", "Teams", "Organization", "Usage and limits"])
  expect(await search("usage")).toContain("Usage and limits")
  await act(async () => root.render(null))
  await openTeams(
    usage(async () => {
      throw new Error("store unavailable")
    }),
  )
  expect(navNames()).toEqual(["People", "Teams", "Organization", "Usage and limits"])
})

it("[USAGE-006|test|asked-again-on-open] Settings asks again each time it opens, so a person who stopped being an admin loses the page", async () => {
  let admin = true
  const gateway = usage(async () => {
    if (!admin) throw new NessaRpcError("not_allowed", "admins only")
    return { revision: 1, limits: [] }
  })
  await openTeams(gateway)
  expect(navNames()).toEqual(["People", "Teams", "Organization", "Usage and limits"])
  admin = false
  await act(async () => root.render(null))
  await openTeams(gateway)
  expect(navNames()).toEqual(["People", "Teams", "Organization"])
})

it("[USAGE-006|test|one-limits-read] a Try again on the page that the gateway then refuses takes the page away at once", async () => {
  let answer: "down" | "refused" = "down"
  await openTeams(
    usage(async () => {
      if (answer === "down") throw new Error("store unavailable")
      throw new NessaRpcError("not_allowed", "admins only")
    }),
  )
  expect(navNames()).toEqual(["People", "Teams", "Organization", "Usage and limits"])
  const item = [...document.querySelectorAll<HTMLElement>(".settings-nav-item")].find(
    (each) => each.textContent?.trim() === "Usage and limits",
  )
  await act(async () => item?.click())
  await act(async () => {})
  answer = "refused"
  const again = [
    ...document.querySelectorAll<HTMLButtonElement>("#settings-panel button"),
  ].find((each) => each.textContent === "Try again")
  expect(again).toBeDefined()
  await act(async () => again?.click())
  await act(async () => {})
  expect(navNames()).not.toContain("Usage and limits")
})
