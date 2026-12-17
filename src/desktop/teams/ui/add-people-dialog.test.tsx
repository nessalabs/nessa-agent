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

  it("explains local gateway limitation and offers no invite when search finds no match", () => {
    renderDialog({ invite: { status: "unmanaged", reason: "local" } })
    typeSearch("bob@acme.test")

    expect(document.body.textContent).toContain("No match.")
    expect(document.body.textContent).toContain(
      "This gateway has no sign-in for other people. Connect a team gateway to invite them.",
    )
    expect(inviteButtons()).toHaveLength(0)
  })

  it("explains provider-managed membership and offers no invite when search finds no match", () => {
    renderDialog({ invite: { status: "unmanaged", reason: "provider" } })
    typeSearch("bob@acme.test")

    expect(document.body.textContent).toContain("No match.")
    expect(document.body.textContent).toContain(
      "People come from your identity provider. Add them there.",
    )
    expect(inviteButtons()).toHaveLength(0)
  })

  it.each([
    {
      label: "local",
      invite: { status: "unmanaged" as const, reason: "local" as const },
      expected:
        "This gateway has no sign-in for other people. Connect a team gateway to invite them.",
    },
    {
      label: "provider",
      invite: { status: "unmanaged" as const, reason: "provider" as const },
      expected: "People come from your identity provider. Add them there.",
    },
  ])(
    "explains $label unmanaged gateway when everyone is already in the team",
    ({ invite, expected }) => {
      renderDialog({ everyone: everyoneAlreadyInTeam, invite })

      expect(document.body.textContent).toContain("Everyone is already in this team.")
      expect(document.body.textContent).toContain(expected)
      expect(inviteButtons()).toHaveLength(0)
    },
  )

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
    expect(document.querySelector(".teams-picker-note")).toBeNull()
  })

  it("shows footer Invite… only for managed invites when candidates are listed", () => {
    renderDialog({ invite: { status: "managed", onInvite: vi.fn() } })
    expect(inviteButtons().map((button) => button.textContent?.trim())).toEqual([
      "Invite…",
    ])
    expect(document.querySelector(".teams-picker-note")).toBeNull()

    renderDialog({ invite: { status: "unmanaged", reason: "local" } })
    expect(inviteButtons()).toHaveLength(0)
    expect(document.querySelector(".teams-picker-note")).toBeNull()

    renderDialog({})
    expect(inviteButtons()).toHaveLength(0)
    expect(document.querySelector(".teams-picker-note")).toBeNull()
  })

  it("shows neither an invite button nor an unmanaged reason while invite status is unknown", () => {
    renderDialog({})
    typeSearch("bob@acme.test")

    expect(document.body.textContent).toContain("No match.")
    expect(inviteButtons()).toHaveLength(0)
    expect(document.querySelector(".teams-picker-note")).toBeNull()
  })

  it("offers Join an organization on a local unmanaged gateway when callback is provided", () => {
    const onJoinOrganization = vi.fn()
    renderDialog({
      everyone: everyoneAlreadyInTeam,
      invite: { status: "unmanaged", reason: "local", onJoinOrganization },
    })

    expect(inviteButtons()).toHaveLength(0)
    const joinBtn = [...document.querySelectorAll<HTMLButtonElement>("button")].find(
      (button) => button.textContent?.trim() === "Join an organization",
    )
    expect(joinBtn).toBeDefined()
    act(() => joinBtn?.click())
    expect(onJoinOrganization).toHaveBeenCalledTimes(1)
  })
})
