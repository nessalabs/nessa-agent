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

it("opens AddPeopleDialog on the first click on a sub-team and reuses the gateway invites read for the Invite bridge", async () => {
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
        { groupId: "org", parentId: null, name: "Acme", memberCount: 1 },
        { groupId: "eng", parentId: "org", name: "Engineering", memberCount: 1 },
      ],
    }),
    people: async () => [
      { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
    ],
    profiles: async () => ({ revision: 1, profiles: [], models: [] }),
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

  expect(invited).toHaveBeenCalledTimes(1)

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

it.each([
  {
    reason: "local" as const,
    expected:
      "This gateway has no sign-in for other people. Connect a team gateway to invite them.",
  },
  {
    reason: "provider" as const,
    expected: "People come from your identity provider. Add them there.",
  },
])(
  "waits for invites to resolve without flashing and then explains $reason unmanaged membership on No match",
  async ({ reason, expected }) => {
    let resolveInvites!: (value: { managed: false; reason: "local" | "provider" }) => void
    const invited = vi.fn(
      () =>
        new Promise<{ managed: false; reason: "local" | "provider" }>((resolve) => {
          resolveInvites = resolve
        }),
    )
    const gateway = {
      list: async () => ({
        revision: 1,
        teams: [
          { groupId: "org", parentId: null, name: "Acme", memberCount: 2 },
          { groupId: "eng", parentId: "org", name: "Engineering", memberCount: 1 },
        ],
      }),
      people: async (teamId: string) =>
        teamId === "org"
          ? [
              {
                principalId: "p_1",
                membershipId: "m_1",
                name: "Saurav",
                revision: 1,
                you: true,
              },
              { principalId: "p_2", membershipId: "m_2", name: "Alice", revision: 1 },
            ]
          : [
              {
                principalId: "p_1",
                membershipId: "m_1",
                name: "Saurav",
                revision: 1,
                you: true,
              },
            ],
      profiles: async () => ({ revision: 1, profiles: [], models: [] }),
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

    const add = document.querySelector<HTMLButtonElement>(
      'button[aria-label="Add people"]',
    )
    act(() => add?.click())
    await flush()

    const search = document.querySelector<HTMLInputElement>(
      'input[aria-label="Find someone"]',
    )
    expect(search).not.toBeNull()
    const setter = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )?.set
    act(() => {
      setter?.call(search, "zzz@acme.test")
      search?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await flush()

    expect(invited).toHaveBeenCalledTimes(1)
    expect(document.body.textContent).toContain("No match.")
    expect(document.querySelector(".teams-picker-note")).toBeNull()
    expect(
      [...document.querySelectorAll<HTMLButtonElement>("button")].filter((each) =>
        each.textContent?.includes("Invite"),
      ),
    ).toHaveLength(0)

    resolveInvites({ managed: false, reason })
    await flush()

    expect(document.body.textContent).toContain("No match.")
    expect(document.body.textContent).toContain(expected)
    expect(
      [...document.querySelectorAll<HTMLButtonElement>("button")].filter((each) =>
        each.textContent?.includes("Invite"),
      ),
    ).toHaveLength(0)
  },
)

it("degrades silently without invite button or unmanaged note when reading invites fails", async () => {
  const invited = vi.fn(async () => {
    throw new Error("gateway offline")
  })
  const gateway = {
    list: async () => ({
      revision: 1,
      teams: [
        { groupId: "org", parentId: null, name: "Acme", memberCount: 1 },
        { groupId: "eng", parentId: "org", name: "Engineering", memberCount: 1 },
      ],
    }),
    people: async () => [
      { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
    ],
    profiles: async () => ({ revision: 1, profiles: [], models: [] }),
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

  const add = document.querySelector<HTMLButtonElement>('button[aria-label="Add people"]')
  act(() => add?.click())
  await flush()

  expect(invited).toHaveBeenCalledTimes(1)
  expect(document.body.textContent).toContain("Everyone is already in this team.")
  expect(document.querySelector(".teams-picker-note")).toBeNull()
  expect(
    [...document.querySelectorAll<HTMLButtonElement>("button")].filter((each) =>
      each.textContent?.includes("Invite"),
    ),
  ).toHaveLength(0)
})
