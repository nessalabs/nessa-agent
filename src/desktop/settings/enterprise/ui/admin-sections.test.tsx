// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { AdminRefusal, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import { AdminChanges } from "./admin-changes"
import { AdminSections, InviteAction, JoinEnterprise } from "./admin-sections"
import { EnterpriseAdminProvider } from "./enterprise-admin-context"

let root: Root
let host: HTMLDivElement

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

const person = (id: string, name: string) => ({
  person: id,
  name,
  email: null,
  standing: "active" as const,
  organizations: [{ organization: "o", name: "Orbit" }],
})

function fake(over: Partial<EnterpriseAdmin> = {}): EnterpriseAdmin {
  return {
    invites: vi.fn(async () => ({
      invites: [
        {
          invite: "i1",
          organizationName: "Field",
          issuedBy: { person: "p1", name: "Maya" },
          expiresAtMs: 1,
        },
      ],
      complete: true,
    })),
    admins: vi.fn(async () => [
      { person: "p1", name: "Maya", organizationName: "Orbit" },
    ]),
    people: vi.fn(async () => ({
      people: [person("p1", "Maya"), person("p2", "Jonas")],
      after: null,
    })),
    inspectInvite: vi.fn(async () => ({
      enterpriseName: "Acme",
      organizationName: "Mine",
      expiresAtMs: 1,
      authorityOrigin: "https://acme.example",
      fingerprint: "AAAA-BBBB-CCCC-DDDD",
    })),
    waitingInvite: vi.fn(async () => null),
    join: vi.fn(async () => {}),
    run: vi.fn(async () => ({})),
    ...over,
  }
}

async function show(admin: EnterpriseAdmin | undefined, node: React.ReactNode) {
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_800_000_000_000.4} elapsed={() => 0}>
        <EnterpriseAdminProvider admin={admin}>
          <AdminChanges reread={reread}>{node}</AdminChanges>
        </EnterpriseAdminProvider>
      </ClockProvider>,
    ),
  )
  await act(async () => {})
}

const reread = vi.fn()
const Sections = ({ isAdmin }: { isAdmin: boolean }) => (
  <AdminSections isAdmin={isAdmin} revision={9} />
)

const text = () => host.textContent ?? ""
const click = async (el: Element | null | undefined) => {
  if (!el) throw new Error("missing element")
  await act(async () => (el as HTMLElement).click())
  await act(async () => {})
}
const button = (label: string, within: ParentNode = document) =>
  [...within.querySelectorAll("button")].find(
    (each) => each.textContent?.trim() === label,
  )

it("[ENTORG-030|test|sections-shown] an enterprise admin sees invited organizations, people and admins", async () => {
  await show(fake(), <Sections isAdmin />)
  expect(text()).toContain("Invited")
  expect(text()).toContain("Field")
  expect(text()).toContain("Jonas")
  expect(text()).toContain("Enterprise admins")
})

it("[ENTORG-030|test|sections-hidden-until-backend] a gateway without the methods shows none of them and no error", async () => {
  const gone = () => Promise.reject(new AdminRefusal("method_not_found"))
  await show(fake({ invites: gone, admins: gone, people: gone }), <Sections isAdmin />)
  expect(host.querySelector("[data-enterprise-section]")).toBeNull()
  expect(text()).not.toContain("Try again")
})

it("[ENTORG-030|test|withdraw-invite] withdrawing asks the gateway and rereads the list", async () => {
  const admin = fake()
  await show(admin, <Sections isAdmin />)
  await click(button("Withdraw", host))
  expect(admin.run).toHaveBeenCalledWith(
    { kind: "withdrawInvite", invite: "i1" },
    9,
    expect.anything(),
  )
  expect(admin.invites).toHaveBeenCalledTimes(2)
})

it("[ENTORG-030|test|refusal-shown] a refused change says why and keeps the list", async () => {
  const admin = fake({
    run: vi.fn(() => Promise.reject(new AdminRefusal("not_allowed"))),
  })
  await show(admin, <Sections isAdmin />)
  await click(button("Withdraw", host))
  expect(text()).toContain("Only an enterprise admin can change this.")
  expect(text()).toContain("Field")
})

it("[ENTORG-031|test|last-admin-refusal-from-gateway] removing the only admin asks the gateway and says its refusal", async () => {
  const admin = fake({
    run: vi.fn(() => Promise.reject(new AdminRefusal("enterprise_last_admin"))),
  })
  await show(admin, <Sections isAdmin />)
  await click(button("Remove", host))
  expect(admin.run).toHaveBeenCalledWith(
    { kind: "setAdmins", admins: [] },
    9,
    expect.anything(),
  )
  expect(text()).toContain("The enterprise needs an admin.")
})

it("[ENTORG-031|test|add-needs-admins-read] adding is offered only once the admins were read", async () => {
  await show(
    fake({ admins: () => Promise.reject(new Error("down")) }),
    <Sections isAdmin />,
  )
  const add = host.querySelector(
    'button[aria-label="Add enterprise admin"]',
  ) as HTMLButtonElement
  expect(add.disabled).toBe(true)
})

it("[ENTORG-031|test|members-see-admins-only] a member sees the admins and no invites or people", async () => {
  await show(fake(), <Sections isAdmin={false} />)
  expect(text()).toContain("Enterprise admins")
  expect(text()).not.toContain("Invited")
  expect(host.querySelector("[data-enterprise-section=people]")).toBeNull()
})

it("[ENTORG-031|test|hidden-admin-has-no-id] an admin whose name the gateway is not sent is not shown as an id", async () => {
  const admins = async () => [{ person: "person-1", name: null, organizationName: null }]
  await show(fake({ admins }), <Sections isAdmin={false} />)
  expect(text()).toContain("Admin in another organization")
  expect(text()).not.toContain("person-1")
})

type Steps = Parameters<EnterpriseAdmin["run"]>[2]

function waiting() {
  const steps: Steps[] = []
  const run = vi.fn<EnterpriseAdmin["run"]>(
    (_change, _revision, given) =>
      new Promise((_resolve, reject) => {
        steps.push(given)
        given.signal.addEventListener("abort", () =>
          reject(new AdminRefusal("cancelled")),
        )
      }),
  )
  const step = (number = 0) => {
    const given = steps[number]
    if (!given) throw new Error("nothing was asked")
    return given
  }
  return { run, step }
}

const disabled = (label: string) =>
  (button(label, host) as HTMLButtonElement | undefined)?.disabled

it("[ENTORG-033|test|sign-in-waits-and-cancels] a change waiting for the browser says so, and Cancel ends it without a refusal", async () => {
  const open = vi.fn()
  const { run, step } = waiting()
  await show(fake({ run }), <Sections isAdmin />)
  await click(button("Withdraw", host))
  await act(async () => step().signingIn(open))
  expect(text()).toContain("Confirm it’s you in your browser.")
  await click(button("Open again", host))
  expect(open).toHaveBeenCalledTimes(1)
  await click(button("Cancel", host))
  expect(text()).not.toContain("Confirm it’s you")
  expect(text()).not.toContain("Couldn’t change the enterprise.")
  expect(disabled("Withdraw")).toBe(false)
})

it("stops asking for the browser once the person is back, while the change is sent", async () => {
  const { run, step } = waiting()
  await show(fake({ run }), <Sections isAdmin />)
  await click(button("Withdraw", host))
  await act(async () => step().signingIn(() => {}))
  await act(async () => step().signedIn())
  expect(text()).not.toContain("Confirm it’s you")
  expect(disabled("Withdraw")).toBe(true)
})

it("[ENTORG-032|test|one-change-across-the-page] a change under way in one section holds every other section's changes", async () => {
  const { run } = waiting()
  await show(fake({ run }), <Sections isAdmin />)
  await click(button("Withdraw", host))
  expect(disabled("Remove")).toBe(true)
  await click(button("Remove", host))
  expect(run).toHaveBeenCalledTimes(1)
})

it("[ENTORG-033|test|leaving-cancels-the-sign-in] leaving gives up a change before and after its browser opened", async () => {
  for (const opened of [false, true]) {
    const { run, step } = waiting()
    await show(fake({ run }), <Sections isAdmin />)
    await click(button("Withdraw", host))
    if (opened) await act(async () => step().signingIn(() => {}))
    expect(step().signal.aborted).toBe(false)
    await show(fake(), <p>elsewhere</p>)
    expect(step().signal.aborted).toBe(true)
  }
})

it("[ENTORG-033|test|leaving-cancels-the-sign-in] closing the invite dialog gives up its change", async () => {
  const { run, step } = waiting()
  await show(fake({ run }), <InviteAction revision={9} />)
  await click(host.querySelector('button[aria-label="Invite an organization"]'))
  const input = document.querySelector(".enterprise-dialog input") as HTMLInputElement
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Orbit",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await click(button("Create invite"))
  await click(button("Cancel"))
  expect(step().signal.aborted).toBe(true)
})

it("says when the gateway could not list every open invite", async () => {
  const { invites } = await fake().invites()
  const cut = async () => ({ invites, complete: false })
  await show(fake({ invites: cut }), <Sections isAdmin />)
  expect(text()).toContain("Showing the first 1.")
})

it("[ENTORG-032|test|moved-rereads] a change refused because the enterprise moved reads it again", async () => {
  reread.mockClear()
  const admin = fake({ run: () => Promise.reject(new AdminRefusal("revision_moved")) })
  await show(admin, <Sections isAdmin />)
  await click(button("Withdraw", host))
  expect(text()).toContain("Something changed. Try again.")
  expect(reread).toHaveBeenCalledTimes(1)
  expect(admin.invites).toHaveBeenCalledTimes(2)
})

it("[ENTORG-029|test|join-review-then-join] joining shows the fingerprint to compare before it joins", async () => {
  const admin = fake()
  const joined = vi.fn()
  await show(admin, <JoinEnterprise onJoined={joined} />)
  await click(button("Join an enterprise…", host))
  const input = document.querySelector("input") as HTMLInputElement
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "NESSA-INVITE-1.abc")
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await click(button("Next"))
  expect(admin.inspectInvite).toHaveBeenCalledWith("NESSA-INVITE-1.abc")
  expect(document.body.textContent).toContain("AAAA-BBBB-CCCC-DDDD")
  expect(admin.join).not.toHaveBeenCalled()
  await click(button("Join"))
  expect(admin.join).toHaveBeenCalledWith("NESSA-INVITE-1.abc")
  expect(joined).toHaveBeenCalledTimes(1)
})

it("[ENTORG-035|test|start-what-waits] an enterprise set up beside the gateway is started without typing its invite", async () => {
  const token = "NESSA-INVITE-1.own"
  const invite = await fake().inspectInvite(token)
  const admin = fake({ waitingInvite: async () => ({ token, invite }) })
  const joined = vi.fn()
  await show(admin, <JoinEnterprise onJoined={joined} />)
  await click(button("Start enterprise…", host))
  expect(document.body.textContent).toContain(`Start ${invite.enterpriseName}?`)
  expect(document.body.textContent).toContain(invite.fingerprint)
  expect(document.querySelector("[role=dialog]")?.textContent).not.toContain("Back")
  await click(button("Cancel"))
  await click(button("Join an enterprise…", host))
  expect(document.querySelector("[role=dialog] input")).toHaveProperty("value", "")
  await click(button("Cancel"))
  await click(button("Start enterprise…", host))
  await click(button("Start"))
  expect(admin.join).toHaveBeenCalledWith(token)
  expect(joined).toHaveBeenCalledTimes(1)
})

it("[ENTORG-035|test|join-never-waits-on-start] joining is offered before the waiting invite is known and without it", async () => {
  let fail: (error: unknown) => void = () => {}
  const pending = new Promise<null>((_, reject) => (fail = reject))
  await show(
    fake({ waitingInvite: () => pending }),
    <JoinEnterprise onJoined={() => {}} />,
  )
  expect(button("Join an enterprise…", host)).toBeDefined()
  await act(async () => fail(new AdminRefusal("unavailable")))
  expect(button("Join an enterprise…", host)).toBeDefined()
  expect(button("Start enterprise…", host)).toBeUndefined()
})

it("[ENTORG-035|test|a-spent-invite-is-no-longer-offered] what waits is read again when the dialog closes", async () => {
  const token = "NESSA-INVITE-1.own"
  const invite = await fake().inspectInvite(token)
  let kept: { token: string; invite: typeof invite } | null = { token, invite }
  const admin = fake({
    waitingInvite: async () => kept,
    join: vi.fn(async () => {
      kept = null
      throw new AdminRefusal("invite_spent")
    }),
  })
  await show(admin, <JoinEnterprise onJoined={() => {}} />)
  await click(button("Start enterprise…", host))
  await click(button("Start"))
  await click(button("Cancel"))
  expect(button("Start enterprise…", host)).toBeUndefined()
  expect(button("Join an enterprise…", host)).toBeDefined()
})

it("[ENTORG-029|test|join-refusal-on-token-step] an invalid invite is said on the step that asked", async () => {
  const admin = fake({
    inspectInvite: vi.fn(() => Promise.reject(new AdminRefusal("invite_token_invalid"))),
  })
  await show(admin, <JoinEnterprise onJoined={() => {}} />)
  await click(button("Join an enterprise…", host))
  const input = document.querySelector("input") as HTMLInputElement
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "bad")
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await click(button("Next"))
  expect(document.body.textContent).toContain("That isn’t a valid invite.")
  expect(admin.join).not.toHaveBeenCalled()
})

it("[ENTORG-030|test|invite-expires-at-a-date] a new invite asks for a whole expiry date after now, with the revision read", async () => {
  const admin = fake({
    run: vi.fn(async () => ({
      invite: {
        invite: "i2",
        token: "NESSA-INVITE-1.x",
        fingerprint: "AAAA-BBBB-CCCC-DDDD",
        expiresAtMs: 1,
      },
    })),
  })
  const before = 1_800_000_000_000
  await show(
    admin,
    <>
      <Sections isAdmin />
      <InviteAction revision={9} />
    </>,
  )
  await click(host.querySelector('button[aria-label="Invite an organization"]'))
  const input = document.querySelector("[role=dialog] input") as HTMLInputElement
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "Field")
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await click(button("Create invite"))
  const [change, revision] = (admin.run as ReturnType<typeof vi.fn>).mock.calls[0] as [
    { kind: string; expiresAtMs: number },
    number,
  ]
  expect(change.kind).toBe("invite")
  expect(change.expiresAtMs).toBeGreaterThan(before + 86_400_000)
  expect(Number.isInteger(change.expiresAtMs)).toBe(true)
  expect(revision).toBe(9)
  expect(document.body.textContent).toContain("AAAA-BBBB-CCCC-DDDD")
})

it("[ENTORG-030|test|show-more-drops-old-query] a page that arrives after the search changed is not shown", async () => {
  let release: (page: {
    people: ReturnType<typeof person>[]
    after: string | null
  }) => void = () => {}
  const people = vi.fn((query: string, after: string | null) => {
    if (after)
      return new Promise<{ people: ReturnType<typeof person>[]; after: string | null }>(
        (resolve) => (release = resolve),
      )
    return Promise.resolve({
      people: [person(`p-${query}`, `Only ${query || "all"}`)],
      after: query === "" ? "c1" : null,
    })
  })
  await show(fake({ people }), <Sections isAdmin />)
  await click(button("Show 32 more", host))
  const search = host.querySelector(
    "[data-enterprise-section=people] input",
  ) as HTMLInputElement
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(search, "zed")
    search.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => {})
  await act(async () =>
    release({ people: [person("late", "Late arrival")], after: null }),
  )
  expect(text()).toContain("Only zed")
  expect(text()).not.toContain("Late arrival")
})

it("[ENTORG-031|test|add-picker-follows-pages] the admin picker offers the next page when the first has nobody eligible", async () => {
  const people = vi.fn(async (_query: string, after: string | null) =>
    after
      ? { people: [person("p9", "Zoe Later")], after: null }
      : { people: [person("p1", "Maya")], after: "c1" },
  )
  await show(fake({ people }), <Sections isAdmin />)
  await click(host.querySelector('button[aria-label="Add enterprise admin"]'))
  expect(document.body.textContent).not.toContain("No match.")
  await click(button("Show 32 more", document.querySelector("[role=dialog]") ?? document))
  expect(document.querySelector("[role=dialog]")?.textContent).toContain("Zoe Later")
})

it("[ENTORG-031|test|search-clears-pick] changing the search clears the chosen person so Add cannot submit someone no longer shown", async () => {
  const admin = fake()
  await show(admin, <Sections isAdmin />)
  await click(host.querySelector('button[aria-label="Add enterprise admin"]'))
  const dialog = () => document.querySelector("[role=dialog]") as HTMLElement
  await click(dialog().querySelector("[role=radio], input[type=radio], [role=option]"))
  const add = () => button("Add", dialog()) as HTMLButtonElement
  expect(add().disabled).toBe(false)
  const search = dialog().querySelector("input") as HTMLInputElement
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(search, "zzz")
    search.dispatchEvent(new Event("input", { bubbles: true }))
  })
  expect(add().disabled).toBe(true)
})

it("[ENTORG-031|test|picker-read-failure] a failed people read in the picker says so and offers Try again", async () => {
  const people = vi
    .fn()
    .mockResolvedValueOnce({ people: [person("p1", "Maya")], after: null })
    .mockRejectedValueOnce(new Error("down"))
    .mockResolvedValue({ people: [person("p2", "Jonas")], after: null })
  await show(fake({ people }), <Sections isAdmin />)
  await click(host.querySelector('button[aria-label="Add enterprise admin"]'))
  const dialog = () => document.querySelector("[role=dialog]") as HTMLElement
  expect(dialog().textContent).toContain("Couldn’t read the people.")
  await click(button("Try again", dialog()))
  expect(dialog().textContent).toContain("Jonas")
})
