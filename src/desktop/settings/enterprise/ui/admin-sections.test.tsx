// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { AdminRefusal, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import { AdminSections, JoinStart } from "./admin-sections"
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
    invites: vi.fn(async () => [
      {
        invite: "i1",
        organizationName: "Field",
        issuedBy: { person: "p1", name: "Maya" },
        expiresAtMs: 1,
      },
    ]),
    admins: vi.fn(async () => [{ person: "p1", name: "Maya", organization: "Orbit" }]),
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
    join: vi.fn(async () => {}),
    run: vi.fn(async () => ({})),
    ...over,
  }
}

async function show(admin: EnterpriseAdmin | undefined, node: React.ReactNode) {
  await act(async () =>
    root.render(<EnterpriseAdminProvider admin={admin}>{node}</EnterpriseAdminProvider>),
  )
  await act(async () => {})
}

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
  await show(fake(), <AdminSections isAdmin />)
  expect(text()).toContain("Invited")
  expect(text()).toContain("Field")
  expect(text()).toContain("Jonas")
  expect(text()).toContain("Enterprise admins")
})

it("[ENTORG-030|test|sections-hidden-until-backend] a gateway without the methods shows none of them and no error", async () => {
  const gone = () => Promise.reject(new AdminRefusal("method_not_found"))
  await show(
    fake({ invites: gone, admins: gone, people: gone }),
    <AdminSections isAdmin />,
  )
  expect(host.querySelector("[data-enterprise-section]")).toBeNull()
  expect(text()).not.toContain("Try again")
})

it("[ENTORG-030|test|withdraw-invite] withdrawing asks the gateway and rereads the list", async () => {
  const admin = fake()
  await show(admin, <AdminSections isAdmin />)
  await click(button("Withdraw", host))
  expect(admin.run).toHaveBeenCalledWith({ kind: "withdrawInvite", invite: "i1" })
  expect(admin.invites).toHaveBeenCalledTimes(2)
})

it("[ENTORG-030|test|refusal-shown] a refused change says why and keeps the list", async () => {
  const admin = fake({ run: vi.fn(() => Promise.reject(new AdminRefusal("forbidden"))) })
  await show(admin, <AdminSections isAdmin />)
  await click(button("Withdraw", host))
  expect(text()).toContain("Only an enterprise admin can change this.")
  expect(text()).toContain("Field")
})

it("[ENTORG-031|test|last-admin-stays] the last admin cannot be removed", async () => {
  await show(fake(), <AdminSections isAdmin />)
  const remove = button("Remove", host)
  expect((remove as HTMLButtonElement).disabled).toBe(true)
})

it("[ENTORG-031|test|members-see-admins-only] a member sees the admins and no invites or people", async () => {
  await show(fake(), <AdminSections isAdmin={false} />)
  expect(text()).toContain("Enterprise admins")
  expect(text()).not.toContain("Invited")
  expect(host.querySelector("[data-enterprise-section=people]")).toBeNull()
})

it("[ENTORG-029|test|join-review-then-join] joining shows the fingerprint to compare before it joins", async () => {
  const admin = fake()
  const joined = vi.fn()
  await show(admin, <JoinStart onJoined={joined} />)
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

it("[ENTORG-029|test|join-refusal-on-token-step] an invalid invite is said on the step that asked", async () => {
  const admin = fake({
    inspectInvite: vi.fn(() => Promise.reject(new AdminRefusal("invite_token_invalid"))),
  })
  await show(admin, <JoinStart onJoined={() => {}} />)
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
