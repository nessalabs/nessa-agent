// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { NessaRpcError } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { TeamPerson } from "../model/owner"
import type { TeamChange } from "../model/team-page"
import type { Invited, WaitingInvite } from "../model/team-invites"
import { useInvites, type InviteSent } from "./invites-section"
import { PeoplePage } from "./people-page"

const NOW = 1_800_000_000

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  document.body.innerHTML = ""
})

const flush = async () => {
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

const makePeople = (count: number): readonly TeamPerson[] =>
  Array.from({ length: count }, (_, i) => ({
    principalId: `p_${i + 1}`,
    membershipId: `m_${i + 1}`,
    name: `Person ${i + 1}`,
    ...(i === 0 ? { admin: true, you: true } : {}),
  }))

const makeInvite = (i: number): WaitingInvite => ({
  id: `inv_${i}`,
  email: `user${i}@acme.dev`,
  role: "member",
  expiresAt: NOW + 86_400 * 3,
})

function Harness({
  people,
  read,
  send = () => Promise.resolve(),
  onChange = () => Promise.resolve(),
  onPersonLimit,
}: {
  people: readonly TeamPerson[]
  read: (after?: string) => Promise<Invited>
  send?: (sent: InviteSent) => Promise<void>
  onChange?: (change: TeamChange) => Promise<void>
  onPersonLimit?: (person: TeamPerson, anchor: HTMLElement) => void
}) {
  const invites = useInvites({ read, send, now: NOW })
  return (
    <PeoplePage
      people={{ kind: "read", value: people }}
      invites={invites}
      onChange={onChange}
      placeAction={(action) => action}
      {...(onPersonLimit ? { onPersonLimit } : {})}
    />
  )
}

const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) =>
      each.textContent?.trim() === label || each.getAttribute("aria-label") === label,
  )

const typeSearch = (value: string) => {
  const search = document.querySelector<HTMLInputElement>(
    'input[aria-label="Find someone"]',
  )
  if (!search) throw new Error("no search field")
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(search, value)
    search.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const openInvitedTab = () => {
  const tab = [...document.querySelectorAll<HTMLElement>('[role="radio"], button')].find(
    (el) => el.textContent?.includes("Invited"),
  )
  if (!tab) throw new Error("no Invited tab")
  act(() => tab.click())
}

const menuItem = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (each) => each.textContent?.trim() === label,
  )

const typeName = (value: string) => {
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Person\'s name"]',
  )
  if (!field) throw new Error("no name field")
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  act(() => {
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
}

const everyoneRead = () =>
  Promise.resolve<Invited>({ managed: true, invites: [], whole: true })

const startRenaming = async (name: string) => {
  const trigger = button(`Actions for ${name}`)
  act(() => {
    trigger?.focus()
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  act(() => menuItem("Rename")?.click())
  await flush()
}

describe("PeoplePage", () => {
  it("[GROUP-011|test|people-shows-admins] marks the admins and nobody else", async () => {
    act(() => root.render(<Harness people={makePeople(3)} read={everyoneRead} />))
    await flush()
    expect(
      [...document.querySelectorAll(".teams-item")].map((row) => row.textContent),
    ).toEqual(["Person 1 (you)Admin", "Person 2", "Person 3"])
  })

  it("[GROUP-011|test|people-renames] renames a person at the revision they were read at, and says why when it is refused", async () => {
    const people = makePeople(2).map((person) => ({
      ...person,
      displayName: person.name,
      revision: 7,
    }))
    const onChange = vi
      .fn<(change: TeamChange) => Promise<void>>()
      .mockResolvedValueOnce()
      .mockRejectedValueOnce(new NessaRpcError("person_not_found", "gone"))
    act(() =>
      root.render(<Harness people={people} read={everyoneRead} onChange={onChange} />),
    )
    await flush()
    await startRenaming("Person 2")
    typeName("Mira")
    await flush()
    await startRenaming("Person 2")
    typeName("Noor")
    await flush()
    expect(onChange.mock.calls).toEqual(
      ["Mira", "Noor"].map((name) => [
        { kind: "name", principalId: "p_2", name, revision: 7 },
      ]),
    )
    expect(document.querySelector(".teams-refusal")?.textContent).toBe(
      "That person isn't in this organization any more.",
    )
  })

  it("paginates large people lists and supports search-to-invite", async () => {
    const read = vi.fn(() =>
      Promise.resolve<Invited>({
        managed: true,
        invites: [],
        whole: true,
      }),
    )
    act(() => root.render(<Harness people={makePeople(60)} read={read} />))
    await flush()

    expect(document.querySelectorAll(".teams-item")).toHaveLength(25)
    expect(button("Show 25 more")).toBeDefined()

    act(() => button("Show 25 more")?.click())
    expect(document.querySelectorAll(".teams-item")).toHaveLength(50)
    expect(button("Show 10 more")).toBeDefined()

    typeSearch("new@acme.dev")
    expect(button("Invite new@acme.dev…")).toBeDefined()
  })

  it("cursor-paginates pending invites, says partial search honestly, and surfaces load-more failure", async () => {
    let failNext = true
    const read = vi.fn((after?: string) => {
      if (after === "inv_2" && failNext) {
        failNext = false
        return Promise.reject(new Error("offline"))
      }
      return Promise.resolve<Invited>(
        after === undefined
          ? {
              managed: true,
              invites: [makeInvite(1), makeInvite(2)],
              whole: false,
              next: "inv_2",
            }
          : {
              managed: true,
              invites: [makeInvite(3)],
              whole: true,
            },
      )
    })
    act(() => root.render(<Harness people={makePeople(3)} read={read} />))
    await flush()

    openInvitedTab()
    await flush()

    expect(document.querySelectorAll("[data-invite-row]")).toHaveLength(2)
    expect(button("Load more")).toBeDefined()

    typeSearch("unloaded@acme.dev")
    expect(document.body.textContent).toContain("No match in the first 2 invites.")
    typeSearch("")

    act(() => button("Load more")?.click())
    await flush()
    expect(document.body.textContent).toContain("More invites couldn’t be read.")
    expect(button("Try again")).toBeDefined()

    act(() => button("Try again")?.click())
    await flush()

    expect(read.mock.calls).toEqual([[undefined], ["inv_2"], ["inv_2"]])
    expect(document.querySelectorAll("[data-invite-row]")).toHaveLength(3)
    expect(button("Load more")).toBeUndefined()
  })

  it("surfaces initial invite read failure with a retry action", async () => {
    let fail = true
    const read = vi.fn(() => {
      if (fail) {
        fail = false
        return Promise.reject(new Error("boom"))
      }
      return Promise.resolve<Invited>({
        managed: true,
        invites: [makeInvite(1)],
        whole: true,
      })
    })
    act(() => root.render(<Harness people={makePeople(2)} read={read} />))
    await flush()

    expect(document.body.textContent).toContain("Invites couldn’t be read.")
    act(() => button("Try again")?.click())
    await flush()

    expect(button("Invite…")).toBeDefined()
  })

  it("clears extra loaded pages when a withdraw is refused and restores focus to Invite… on success", async () => {
    let page1: Invited = {
      managed: true,
      invites: [makeInvite(1)],
      whole: false,
      next: "inv_1",
    }
    const read = vi.fn((after?: string) =>
      Promise.resolve<Invited>(
        after === undefined
          ? page1
          : {
              managed: true,
              invites: [makeInvite(2)],
              whole: true,
            },
      ),
    )
    let shouldFail = true
    const send = vi.fn(() => {
      if (shouldFail) {
        shouldFail = false
        page1 = {
          managed: true,
          invites: [makeInvite(1)],
          whole: true,
        }
        return Promise.reject(new Error("gone"))
      }
      page1 = { managed: true, invites: [], whole: true }
      return Promise.resolve()
    })

    act(() => root.render(<Harness people={makePeople(2)} read={read} send={send} />))
    await flush()
    openInvitedTab()
    await flush()

    act(() => button("Load more")?.click())
    await flush()
    expect(document.querySelectorAll("[data-invite-row]")).toHaveLength(2)

    act(() => button("Withdraw the invite for user1@acme.dev")?.click())
    await flush()
    expect(document.querySelectorAll("[data-invite-row]")).toHaveLength(1)

    act(() => button("Withdraw the invite for user1@acme.dev")?.click())
    await flush()
    expect(document.querySelectorAll("[data-invite-row]")).toHaveLength(0)
    expect(document.activeElement).toBe(button("Invite…"))
  })

  it("shows a terse unmanaged label instead of Invite when membership is external or local", async () => {
    act(() =>
      root.render(
        <Harness
          people={makePeople(2)}
          read={() => Promise.resolve({ managed: false, reason: "provider" })}
        />,
      ),
    )
    await flush()

    expect(button("Invite…")).toBeUndefined()
    expect(document.body.textContent).toContain("Managed by identity provider")

    act(() =>
      root.render(
        <Harness
          key="local"
          people={makePeople(2)}
          read={() => Promise.resolve({ managed: false, reason: "local" })}
        />,
      ),
    )
    await flush()
    expect(document.body.textContent).toContain("Local gateway")
  })
})
