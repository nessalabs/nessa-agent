// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { testStore } from "../../workspace/testing"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { TeamsProvider } from "./teams-context"
import { PeopleTab } from "./people-tab"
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

it("[GROUP-011|test|people-renames] sends the name to the gateway, reads the people again before it settles, and says so when they cannot be read", async () => {
  let read = 0
  const people = vi.fn(async () => {
    read += 1
    if (read === 3) throw new Error("offline")
    return [
      {
        principalId: "p_1",
        membershipId: "m_1",
        name: ["Mira", "Noor", "", "Kofi"][read - 1],
        displayName: ["Mira", "Noor", "", "Kofi"][read - 1],
        revision: read,
      },
    ]
  })
  const change = vi.fn(async () => {})
  const gateway = {
    list: async () => ({
      revision: 1,
      teams: [{ groupId: "org", parentId: null, name: "Everyone", memberCount: 1 }],
    }),
    people,
    change,
    membership: async () => "gateway" as const,
    invited: async () => ({ managed: true, invites: [], whole: true }),
  } as unknown as TeamsGateway
  act(() =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <TeamsProvider gateway={gateway}>
            <PeopleTab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await flush()
  const rename = async (from: string, to: string) => {
    const trigger = document.querySelector<HTMLElement>(
      `[aria-label="Actions for ${from}"]`,
    )
    await act(async () => {
      trigger?.focus()
      trigger?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
      )
    })
    await act(async () =>
      [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
        .find((each) => each.textContent === "Rename")
        ?.click(),
    )
    const field = document.querySelector<HTMLInputElement>(
      'input[aria-label="Person\'s name"]',
    )
    if (!field) throw new Error("no name field")
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        field,
        to,
      )
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
    act(() => {
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    await flush()
  }
  const names = () =>
    [...document.querySelectorAll(".teams-item .teams-row-name")].map(
      (each) => each.textContent,
    )

  await rename("Mira", "Noor")
  expect(change).toHaveBeenLastCalledWith(1, "org", {
    kind: "name",
    principalId: "p_1",
    name: "Noor",
    revision: 1,
  })
  expect(names()).toEqual(["Noor"])

  await rename("Noor", "Kofi")
  expect(change).toHaveBeenLastCalledWith(1, "org", {
    kind: "name",
    principalId: "p_1",
    name: "Kofi",
    revision: 2,
  })
  expect(document.body.textContent).toContain("People couldn’t be read again.")
  const again = [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === "Try again",
  )
  act(() => again?.click())
  await flush()
  expect(names()).toEqual(["Kofi"])
  expect(document.body.textContent).not.toContain("couldn’t be read")
})

it("opens AddPeopleDialog on the first click on a sub-team and reuses the gateway invites read for the Invite bridge", async () => {
  const invited = vi.fn(async () => ({
    managed: true as const,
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
    membership: async () => "gateway" as const,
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

it.each([{ reason: "local" as const }, { reason: "provider" as const }])(
  "waits for invites to resolve without flashing and offers no invite where the $reason keeps the people",
  async ({ reason }) => {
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
      membership: async () => "gateway" as const,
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
    expect(
      [...document.querySelectorAll<HTMLButtonElement>("button")].filter((each) =>
        each.textContent?.includes("Invite"),
      ),
    ).toHaveLength(0)

    resolveInvites({ managed: false, reason })
    await flush()

    expect(document.body.textContent).toContain("No match.")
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
    membership: async () => "gateway" as const,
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
  expect(document.body.textContent).toContain("Everyone is already in this group.")
  expect(
    [...document.querySelectorAll<HTMLButtonElement>("button")].filter((each) =>
      each.textContent?.includes("Invite"),
    ),
  ).toHaveLength(0)
})
