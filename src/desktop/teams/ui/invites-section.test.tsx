// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { NessaRpcError } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { Invited, WaitingInvite } from "../model/team-invites"
import { teamTree } from "../model/team-tree"
import { useInvites, type InviteSent } from "./invites-section"
import { TeamPage } from "./team-page"

const NOW = 1_800_000_000
const kofi: WaitingInvite = {
  id: "inv_1",
  email: "kofi@nessa.dev",
  role: "member",
  expiresAt: NOW + 3 * 86_400 + 5,
}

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

function Harness({
  read,
  send,
}: {
  read: () => Promise<Invited>
  send: (sent: InviteSent) => Promise<void>
}) {
  const { action, section } = useInvites({ read, send, now: NOW })
  return (
    <div>
      <div data-action="">{action}</div>
      {section}
    </div>
  )
}

const managed = (invites: readonly WaitingInvite[], whole = true): Invited => ({
  managed: true,
  keeper: "gateway",
  invites,
  whole,
})

async function shown(
  read: () => Promise<Invited>,
  send: (sent: InviteSent) => Promise<void> = () => Promise.resolve(),
) {
  act(() => root.render(<Harness read={read} send={send} />))
  await flush()
}

function held<T>() {
  let resolve: (value: T) => void = () => {}
  let reject: (error: unknown) => void = () => {}
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

const button = (name: string) =>
  [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
  )

const press = (name: string) => {
  const found = button(name)
  if (!found) throw new Error(`no button ${name}`)
  act(() => found.click())
}

const type = (label: string, value: string) => {
  const field = document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)
  if (!field) throw new Error(`no field ${label}`)
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const choose = (from: string, to: string) => {
  const trigger = button(`Role: ${from}`)
  if (!trigger) throw new Error(`no role ${from}`)
  act(() => {
    trigger.dispatchEvent(
      new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
    )
  })
  const item = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
    (each) => each.textContent?.trim() === to,
  )
  if (!item) throw new Error(`no choice ${to}`)
  act(() => item.click())
}

const rows = () =>
  [...document.querySelectorAll("[data-invite-row]")].map(
    (row) => row.querySelector(".teams-row-text")?.textContent,
  )

describe("inviting from the organization's team page", () => {
  it("[IDP-012|test|the-window-offers-inviting-only-where-people-are-managed] offers nothing until the gateway says admins manage people here", async () => {
    await shown(() => new Promise<Invited>(() => {}))
    expect(button("Invite someone")).toBeUndefined()
    await shown(() => Promise.resolve({ managed: false }))
    expect(button("Invite someone")).toBeUndefined()
    expect(document.querySelector("[data-team-invites]")).toBeNull()
  })

  it("[IDP-012|test|the-window-offers-inviting-only-where-people-are-managed] shows inviting on the organization's page and on no team inside it", () => {
    const tree = teamTree([
      { groupId: "org", parentId: null, name: "Org", memberCount: 1 },
      { groupId: "in", parentId: "org", name: "Inside", memberCount: 0 },
    ])
    if (!tree) throw new Error("no tree")
    const page = (teamId: string) =>
      act(() =>
        root.render(
          <TeamPage
            tree={tree}
            teamId={teamId}
            people={{ kind: "read", value: { people: [], complete: true } }}
            everyone={{ kind: "read", value: [] }}
            owned={[]}
            onOpenTeam={() => {}}
            onChange={() => Promise.resolve()}
            inviteAction={<button type="button">Invite someone</button>}
            invites={<div data-team-invites="" />}
          />,
        ),
      )
    page("org")
    expect(button("Invite someone")).toBeDefined()
    expect(document.querySelector("[data-team-invites]")).not.toBeNull()
    page("in")
    expect(button("Invite someone")).toBeUndefined()
    expect(button("Add people")).toBeDefined()
    expect(document.querySelector("[data-team-invites]")).toBeNull()
  })

  it("[IDP-012|test|unread-invites-are-said-not-shown-as-none] says so when invites could not be read, and reads again", async () => {
    const read = vi.fn(() => Promise.reject<Invited>(new Error("no")))
    await shown(read)
    expect(button("Invite someone")).toBeUndefined()
    expect(document.body.textContent).toContain("Invites couldn’t be read.")
    press("Try again")
    await flush()
    expect(read).toHaveBeenCalledTimes(2)
  })

  it("[IDP-012|test|unread-invites-are-said-not-shown-as-none] says so when the read after a change fails, beside what it last read", async () => {
    const read = vi
      .fn<() => Promise<Invited>>()
      .mockResolvedValueOnce(managed([kofi]))
      .mockRejectedValueOnce(new Error("no"))
      .mockResolvedValue(managed([]))
    await shown(read)
    press("Withdraw the invite for kofi@nessa.dev")
    await flush()
    expect(document.body.textContent).toContain("Invites couldn’t be read again.")
    expect(document.body.textContent).not.toContain("waiting")
    expect(rows()).toHaveLength(1)
    press("Try again")
    await flush()
    expect(document.body.textContent).not.toContain("couldn’t be read")
    expect(rows()).toEqual([])
  })

  it("[IDP-012|test|an-invite-waits-with-its-role-and-days] lists who waits with the role and the days left", async () => {
    await shown(() =>
      Promise.resolve(
        managed([kofi, { id: "inv_2", email: "ines@nessa.dev", role: "admin" }]),
      ),
    )
    expect(rows()).toEqual(["kofi@nessa.devMember · 4 days left", "ines@nessa.devAdmin"])
    expect(document.body.textContent).toContain("2 waiting")
  })

  it("[IDP-012|test|a-cut-short-invite-list-is-not-called-whole] does not call a cut-short list the whole list", async () => {
    await shown(() => Promise.resolve(managed([kofi], false)))
    expect(document.body.textContent).toContain("First 1")
    expect(document.body.textContent).not.toContain("1 waiting")
  })

  it("[IDP-012|test|one-press-sends-one-invite-and-a-refusal-keeps-the-draft] sends the invite once and closes when the list has been read again", async () => {
    const priya: WaitingInvite = { id: "inv_3", email: "priya@nessa.dev", role: "admin" }
    const again = held<Invited>()
    const read = vi
      .fn<() => Promise<Invited>>()
      .mockResolvedValueOnce(managed([]))
      .mockReturnValueOnce(again.promise)
    const going = held<void>()
    const send = vi.fn((_: InviteSent) => going.promise)
    await shown(read, send)
    expect(document.querySelector("[data-team-invites] h3")).toBeNull()
    press("Invite someone")
    expect(button("Invite")?.disabled).toBe(true)
    type("Email", " priya@nessa.dev ")
    type("Name", "Priya")
    choose("Member", "Admin")
    const form = document.querySelector("form")
    press("Invite")
    act(() =>
      form?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
    )
    await flush()
    expect(send.mock.calls).toEqual([
      [
        {
          kind: "invite",
          invite: { email: " priya@nessa.dev ", role: "admin", name: "Priya" },
        },
      ],
    ])
    going.resolve()
    await flush()
    expect(read).toHaveBeenCalledTimes(2)
    expect(document.querySelector('input[aria-label="Email"]')).not.toBeNull()
    again.resolve(managed([priya]))
    await flush()
    expect(document.querySelector('input[aria-label="Email"]')).toBeNull()
    expect(rows()).toEqual(["priya@nessa.devAdmin"])
  })

  it("[IDP-012|test|one-press-sends-one-invite-and-a-refusal-keeps-the-draft] holds back only what the gateway's published limits rule out", async () => {
    const send = vi.fn((_: InviteSent) => Promise.resolve())
    await shown(() => Promise.resolve(managed([])), send)
    press("Invite someone")
    type("Email", "a@b@c")
    expect(button("Invite")?.disabled).toBe(false)
    const email = document.querySelector<HTMLInputElement>('input[aria-label="Email"]')
    expect(email?.type).toBe("text")
    expect(email?.form?.checkValidity()).toBe(true)
    type("Name", "\u{1F600}".repeat(64))
    expect(button("Invite")?.disabled).toBe(false)
    type("Name", "\u{1F600}".repeat(65))
    expect(button("Invite")?.disabled).toBe(true)
    expect(document.querySelector('[role="dialog"] .teams-refusal')?.textContent).toBe(
      "That name is too long.",
    )
    press("Invite")
    await flush()
    expect(send).not.toHaveBeenCalled()
  })

  it("[IDP-012|test|one-press-sends-one-invite-and-a-refusal-keeps-the-draft] keeps the draft and says why when the gateway refuses", async () => {
    await shown(
      () => Promise.resolve(managed([])),
      () => Promise.reject(new NessaRpcError("person_standing_conflict", "here")),
    )
    press("Invite someone")
    type("Email", "mira@nessa.dev")
    press("Invite")
    await flush()
    expect(
      document.querySelector<HTMLInputElement>('input[aria-label="Email"]')?.value,
    ).toBe("mira@nessa.dev")
    expect(document.querySelector('[role="dialog"] .teams-refusal')?.textContent).toBe(
      "That email belongs to someone here or to someone who was removed.",
    )
  })

  it("[IDP-012|test|one-press-sends-one-invite-and-a-refusal-keeps-the-draft] says a refusal this build has no name for in the gateway's own code", async () => {
    await shown(
      () => Promise.resolve(managed([])),
      () => Promise.reject(new NessaRpcError("not_allowed", "not an admin")),
    )
    press("Invite someone")
    type("Email", "a@nessa.dev")
    press("Invite")
    await flush()
    expect(document.querySelector('[role="dialog"] .teams-refusal')?.textContent).toBe(
      "Only an admin of this organization invites people.",
    )
  })

  it("[IDP-012|test|a-withdrawal-names-one-invite] withdraws one invite and keeps its row away until the list is read again", async () => {
    const again = held<Invited>()
    const read = vi
      .fn<() => Promise<Invited>>()
      .mockResolvedValueOnce(managed([kofi]))
      .mockReturnValueOnce(again.promise)
    const send = vi.fn((_: InviteSent) => Promise.resolve())
    await shown(read, send)
    press("Withdraw the invite for kofi@nessa.dev")
    await flush()
    expect(send.mock.calls).toEqual([[{ kind: "withdraw", id: "inv_1" }]])
    expect(rows()).toEqual([])
    expect(button("Invite someone")?.disabled).toBe(true)
    again.resolve(managed([]))
    await flush()
    expect(rows()).toEqual([])
    expect(button("Invite someone")?.disabled).toBe(false)
    expect(document.activeElement).toBe(button("Invite someone"))
  })

  it("[IDP-012|test|a-withdrawal-names-one-invite] shows the row again and says why when a withdrawal is refused", async () => {
    await shown(
      () => Promise.resolve(managed([kofi])),
      () => Promise.reject(new NessaRpcError("invite_not_found", "gone")),
    )
    press("Withdraw the invite for kofi@nessa.dev")
    await flush()
    expect(rows()).toHaveLength(1)
    expect(document.body.textContent).toContain("That invite isn't waiting any more.")
  })
})
