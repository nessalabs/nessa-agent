// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { configureStore } from "@reduxjs/toolkit"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { ClockProvider } from "../../../clock"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { OrganizationTab } from "./organization-tab"
import { TeamsProvider } from "./teams-context"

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
  host.remove()
  document.body.innerHTML = ""
})

const store = configureStore({
  reducer: () => ({
    workspace: {
      channels: [
        { id: "atlas", name: "Atlas", owner: { kind: "group", id: "org" }, sessions: [] },
        {
          id: "motion",
          name: "Motion",
          owner: { kind: "group", id: "design" },
          sessions: [],
        },
      ],
      sessions: {},
      catalogs: {},
    },
  }),
})

const gatewayWith = (overrides: Partial<TeamsGateway> = {}) =>
  ({
    list: async () => ({
      revision: 1,
      teams: [
        { groupId: "org", parentId: null, name: "Everyone", memberCount: 2 },
        { groupId: "design", parentId: "org", name: "Design", memberCount: 1 },
      ],
    }),
    people: async () => [],
    membership: async () => "gateway" as const,
    profiles: async () => ({ revision: 1, profiles: [], models: [] }),
    modelKeys: async () => ({ revision: 1, keys: [], fallsBackToOrganization: false }),
    changeKey: async (revision: number) => revision + 1,
    ...overrides,
  }) as unknown as TeamsGateway

async function open(gateway: TeamsGateway) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <TeamsProvider gateway={gateway}>
            <OrganizationTab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

it("[GROUP-011|test|organization-page-holds-what-everyone-shares] shows the keys and profiles of the group that holds everyone, without calling it a team", async () => {
  const modelKeys = vi.fn(gatewayWith().modelKeys)
  const profiles = vi.fn(gatewayWith().profiles)
  await open(gatewayWith({ modelKeys, profiles }))
  expect(modelKeys.mock.calls.map((call) => call[0])).toEqual(["org"])
  expect(profiles.mock.calls.map((call) => call[0])).toEqual(["org"])
  expect(host.textContent).toContain("Atlas")
  expect(host.textContent).not.toContain("Motion")
  const headings = [...host.querySelectorAll("h3")].map((each) => each.textContent)
  expect(headings).toEqual(["Model keys", "Profiles", "Owns"])
  expect(host.textContent).not.toContain("Everyone")
  expect(host.textContent).not.toContain("Design")
})

it("[GROUP-011|test|organization-page-holds-what-everyone-shares] tells a member the gateway refuses that only an admin sees it", async () => {
  await open(
    gatewayWith({
      list: async () => {
        throw new NessaRpcError("not_allowed", "admins only")
      },
    }),
  )
  expect(host.textContent).toContain("Only an admin of this organization can see this.")
  expect(host.querySelector("h3")).toBeNull()
})
