// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { testStore } from "../../workspace/testing"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { TeamsProvider } from "./teams-context"
import { TeamsTab } from "./teams-tab"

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
})

const flush = async () => {
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

it("opens AddPeopleDialog on the first click on a sub-team and lazily loads invites for the Invite bridge", async () => {
  const invited = vi.fn(async () => ({
    managed: true as const,
    keeper: "gateway" as const,
    invites: [],
    whole: true as const,
  }))
  const gateway = {
    list: async () => ({
      revision: 1,
      teams: [
        { id: "org", parentId: null, name: "Acme", memberCount: 1 },
        { id: "eng", parentId: "org", name: "Engineering", memberCount: 1 },
      ],
    }),
    people: async () => [
      { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
    ],
    profiles: async () => ({ revision: 1, profiles: [] }),
    modelKeys: async () => ({ revision: 1, keys: [], fallsBackToOrganization: false }),
    invited,
    sendInvite: async () => {},
  } as unknown as TeamsGateway

  act(() =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <TeamsProvider gateway={gateway}>
            <TeamsTab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await flush()

  const eng = [...document.querySelectorAll<HTMLButtonElement>("button")].find((each) =>
    each.textContent?.includes("Engineering"),
  )
  act(() => eng?.click())
  await flush()

  expect(invited).not.toHaveBeenCalled()

  const add = document.querySelector<HTMLButtonElement>('button[aria-label="Add people"]')
  expect(add).not.toBeNull()
  act(() => add?.click())
  await flush()

  expect(document.body.textContent).toContain("Add people to Engineering")
  expect(invited).toHaveBeenCalledTimes(1)

  const inviteBtn = [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent?.trim() === "Invite someone…",
  )
  expect(inviteBtn).toBeDefined()
  act(() => inviteBtn?.click())
  await flush()

  expect(document.body.textContent).toContain("Invite someone")
})
