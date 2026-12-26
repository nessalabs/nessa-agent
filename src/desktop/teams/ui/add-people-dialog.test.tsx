// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { TeamPerson } from "../model/owner"
import type { Shown } from "../model/team-reads"
import { AddPeopleDialog, type AddPeopleInvite } from "./add-people-dialog"
import type { PeopleList } from "./people-section"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const inTeam: Shown<PeopleList> = {
  kind: "read",
  value: {
    people: [
      { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
    ],
    complete: true,
  },
}

const everyoneWithCandidate: Shown<readonly TeamPerson[]> = {
  kind: "read",
  value: [
    { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
    { principalId: "p_2", membershipId: "m_2", name: "Alice", revision: 1 },
  ],
}

const everyoneAlreadyInTeam: Shown<readonly TeamPerson[]> = {
  kind: "read",
  value: [
    { principalId: "p_1", membershipId: "m_1", name: "Saurav", revision: 1, you: true },
  ],
}

function renderDialog(options: {
  everyone?: Shown<readonly TeamPerson[]>
  invite?: AddPeopleInvite
}) {
  act(() => {
    root.render(
      <AddPeopleDialog
        teamName="Engineering"
        people={inTeam}
        everyone={options.everyone ?? everyoneWithCandidate}
        picks={[]}
        sending={false}
        onPick={() => {}}
        onAdd={() => {}}
        onCancel={() => {}}
        {...(options.invite ? { invite: options.invite } : {})}
      />,
    )
  })
}

function typeSearch(value: string) {
  const input = document.querySelector<HTMLInputElement>(
    'input[aria-label="Find someone"]',
  )
  expect(input).not.toBeNull()
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  act(() => {
    setter?.call(input, value)
    input?.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

function inviteButtons() {
  return [...document.querySelectorAll<HTMLButtonElement>("button")].filter((button) =>
    button.textContent?.includes("Invite"),
  )
}

describe("AddPeopleDialog invite states", () => {
  it("offers Invite with managed invites when search finds no match, keeping the button outside status", () => {
    const onInvite = vi.fn()
    renderDialog({ invite: { status: "managed", onInvite } })
    typeSearch("bob@acme.test")

    expect(document.body.textContent).toContain("No match.")
    const status = document.querySelector('[role="status"]')
    expect(status?.textContent).toContain("No match.")
    expect(status?.querySelector("button")).toBeNull()

    const buttons = inviteButtons()
    expect(buttons).toHaveLength(1)
    expect(buttons[0]?.textContent?.trim()).toBe("Invite bob@acme.test…")
    expect(document.body.textContent).not.toContain("no sign-in for other people")
    expect(document.body.textContent).not.toContain("identity provider")

    act(() => buttons[0]?.click())
    expect(onInvite).toHaveBeenCalledWith("bob@acme.test")
  })

  it.each([
    { reason: "local" as const, noMatch: "No match." },
    {
      reason: "provider" as const,
      noMatch: "Add people at your identity provider.",
    },
  ])(
    "says one line and offers no invite where the $reason decides who is here",
    ({ reason, noMatch }) => {
      renderDialog({ invite: { status: "unmanaged", reason } })
      typeSearch("bob@acme.test")
      expect(document.querySelector(".teams-picker-empty")?.textContent).toBe(noMatch)
      expect(inviteButtons()).toHaveLength(0)
    },
  )

  it.each([
    { reason: "local" as const, nobody: "Everyone is already in this team." },
    { reason: "provider" as const, nobody: "Add people at your identity provider." },
  ])(
    "says one line when nobody is left to add and the $reason decides who is here",
    ({ reason, nobody }) => {
      renderDialog({
        everyone: everyoneAlreadyInTeam,
        invite: { status: "unmanaged", reason },
      })
      expect(document.querySelector(".teams-picker-empty")?.textContent).toBe(nobody)
      expect(inviteButtons()).toHaveLength(0)
    },
  )

  it("offers only Done when there is nobody left to add", () => {
    renderDialog({ everyone: everyoneAlreadyInTeam })
    const names = [...document.querySelectorAll(".teams-dialog-actions button")].map(
      (each) => each.textContent,
    )
    expect(names).toEqual(["Done"])
  })

  it("offers Invite someone… with managed invites when everyone is already in the team", () => {
    const onInvite = vi.fn()
    renderDialog({
      everyone: everyoneAlreadyInTeam,
      invite: { status: "managed", onInvite },
    })

    expect(document.body.textContent).toContain("Everyone is already in this team.")
    const buttons = inviteButtons()
    expect(buttons).toHaveLength(1)
    expect(buttons[0]?.textContent?.trim()).toBe("Invite someone…")
  })

  it("shows footer Invite… only for managed invites when candidates are listed", () => {
    renderDialog({ invite: { status: "managed", onInvite: vi.fn() } })
    expect(inviteButtons().map((button) => button.textContent?.trim())).toEqual([
      "Invite…",
    ])

    renderDialog({ invite: { status: "unmanaged", reason: "local" } })
    expect(inviteButtons()).toHaveLength(0)

    renderDialog({})
    expect(inviteButtons()).toHaveLength(0)
  })

  it("shows neither an invite button nor an unmanaged reason while invite status is unknown", () => {
    renderDialog({})
    typeSearch("bob@acme.test")

    expect(document.body.textContent).toContain("No match.")
    expect(inviteButtons()).toHaveLength(0)
  })
})
