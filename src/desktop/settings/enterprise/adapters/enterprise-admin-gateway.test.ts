import { NessaRpcError } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import { codeOf } from "./enterprise-admin"
import { enterpriseAdminGateway } from "./enterprise-admin-gateway"
import type { EnterpriseCalls } from "./enterprise-gateway"

const prepared = { revision: 9, nonce: "n", issuer: "https://id.example", clientId: "c" }

function gateway(organization: object, signIn = vi.fn(async () => "id-token")) {
  const calls = { organization } as unknown as EnterpriseCalls
  return {
    signIn,
    admin: enterpriseAdminGateway({ connected: async () => calls, signIn }),
  }
}

const steps = (stop = new AbortController()) => ({
  signal: stop.signal,
  signingIn: () => {},
  signedIn: () => {},
})

const refusal = (code: string, details?: unknown) =>
  new NessaRpcError(code, "refused", details)

it("[ENTORG-033|test|served-change-carries-proof] signs in for the prepared change and sends that token at the same revision", async () => {
  const prepareEnterpriseChange = vi.fn(async () => prepared)
  const setEnterpriseAdmins = vi.fn(async () => ({ revision: 10 }))
  const { admin, signIn } = gateway({ prepareEnterpriseChange, setEnterpriseAdmins })
  const told = steps()
  await admin.run({ kind: "setAdmins", admins: ["p1", "p2"] }, 9, told)
  expect(prepareEnterpriseChange).toHaveBeenCalledWith({
    method: "enterprise.setAdmins",
    params: { admins: ["p1", "p2"] },
  })
  expect(signIn).toHaveBeenCalledWith(
    { nonce: "n", issuer: "https://id.example", clientId: "c" },
    told,
  )
  expect(setEnterpriseAdmins).toHaveBeenCalledWith({
    admins: ["p1", "p2"],
    ifRevision: 9,
    idToken: "id-token",
  })
})

it("[ENTORG-033|test|no-proof-without-a-nonce] sends no token where the gateway asks for none", async () => {
  const revokeEnterpriseInvite = vi.fn(async () => ({ revision: 10 }))
  const { admin, signIn } = gateway({
    prepareEnterpriseChange: async () => ({ ...prepared, nonce: null }),
    revokeEnterpriseInvite,
  })
  await admin.run({ kind: "withdrawInvite", invite: "i1" }, 9, steps())
  expect(signIn).not.toHaveBeenCalled()
  expect(revokeEnterpriseInvite).toHaveBeenCalledWith({ invite: "i1", ifRevision: 9 })
})

it("[ENTORG-033|test|moved-before-sign-in] asks nobody to sign in for a change to an enterprise that moved on", async () => {
  const { admin, signIn } = gateway({
    prepareEnterpriseChange: async () => ({ ...prepared, revision: 10 }),
  })
  const run = admin.run({ kind: "withdrawInvite", invite: "i1" }, 9, steps())
  expect(codeOf(await run.catch((error: unknown) => error))).toBe("revision_moved")
  expect(signIn).not.toHaveBeenCalled()
})

it("[ENTORG-033|test|sign-in-cancelled] sends nothing when the change was given up while its proof was fetched", async () => {
  const stop = new AbortController()
  const revokeEnterpriseInvite = vi.fn()
  const signIn = vi.fn(async () => {
    stop.abort()
    return "id-token"
  })
  const { admin } = gateway(
    { prepareEnterpriseChange: async () => prepared, revokeEnterpriseInvite },
    signIn,
  )
  const run = admin.run({ kind: "withdrawInvite", invite: "i1" }, 9, steps(stop))
  expect(codeOf(await run.catch((error: unknown) => error))).toBe("cancelled")
  expect(revokeEnterpriseInvite).not.toHaveBeenCalled()
})

it("[ENTORG-031|test|cut-admins-are-not-edited] refuses a list of admins the gateway had to cut, because it is sent back whole", async () => {
  const { admin } = gateway({
    listEnterpriseAdmins: async () => ({ items: [], complete: false }),
  })
  const read = await admin.admins().catch((error: unknown) => error)
  expect(codeOf(read)).toBe("admins_incomplete")
})

it("says the enterprise's own reason for a refusal, and none for a failure that is no refusal", async () => {
  const codeFor = async (error: Error) => {
    const { admin } = gateway({ joinEnterprise: () => Promise.reject(error) })
    return codeOf(await admin.join("t").catch((caught: unknown) => caught))
  }
  const refused = refusal("enterprise_refused", { refusal: "invite_spent" })
  expect(await codeFor(refused)).toBe("invite_spent")
  expect(await codeFor(refusal("unavailable"))).toBe("unavailable")
  expect(await codeFor(new Error("socket closed"))).toBe("failed")
})

it("reads invites, admins and pages of people as the screens show them", async () => {
  const listEnterprisePeople = vi.fn(async () => ({ items: [], next: "p9" }))
  const { admin } = gateway({
    listEnterpriseInvites: async () => ({ items: [{ invite: "i1" }], complete: true }),
    listEnterpriseAdmins: async () => ({
      items: [
        { person: "p1", name: "Ada", organization: { organization: "o", name: "Orbit" } },
        { person: "p2", name: null, organization: null },
      ],
      complete: true,
    }),
    listEnterprisePeople,
  })
  expect(await admin.invites()).toEqual({
    invites: [{ invite: "i1" }],
    complete: true,
  })
  expect(await admin.admins()).toEqual([
    { person: "p1", name: "Ada", organizationName: "Orbit" },
    { person: "p2", name: null, organizationName: null },
  ])
  expect(await admin.people(" ", null)).toEqual({ people: [], after: "p9" })
  expect(listEnterprisePeople).toHaveBeenLastCalledWith({})
  await admin.people(" ada ", "p9")
  expect(listEnterprisePeople).toHaveBeenLastCalledWith({ query: "ada", after: "p9" })
})

it("[ENTORG-035|test|a-waiting-invite-is-read-whole] shows a waiting invite with what it says, and none when none waits", async () => {
  const invite = { enterpriseName: "Acme" }
  const getEnterpriseInvite = vi.fn(async () => invite)
  const waits = (token: string | null) =>
    gateway({
      getEnterpriseWaitingInvite: async () => ({ token }),
      getEnterpriseInvite,
    }).admin.waitingInvite()
  expect(await waits(null)).toBeNull()
  expect(getEnterpriseInvite).not.toHaveBeenCalled()
  expect(await waits("t")).toEqual({ token: "t", invite })
  expect(getEnterpriseInvite).toHaveBeenCalledWith({ token: "t" })
})
