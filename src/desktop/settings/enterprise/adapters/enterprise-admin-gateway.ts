import { refusalCode, refusalDetails } from "@nessa/client/internal"
import { cancelledCode, movedCode } from "../model/admin-call"
import type { AdminAnswer, AdminChange } from "../model/enterprise-admin"
import type { AdminSignIn } from "./admin-sign-in"
import { AdminRefusal, type EnterpriseAdmin } from "./enterprise-admin"
import type { EnterpriseCalls } from "./enterprise-gateway"

type Preparing = Parameters<EnterpriseCalls["organization"]["prepareEnterpriseChange"]>[0]

function reasonOf(error: unknown): string | undefined {
  const code = refusalCode(error)
  if (code !== "enterprise_refused") return code
  const details = refusalDetails(error) as { refusal?: unknown } | null | undefined
  return typeof details?.refusal === "string" ? details.refusal : code
}

async function told<T>(answer: Promise<T>): Promise<T> {
  try {
    return await answer
  } catch (error) {
    if (error instanceof AdminRefusal) throw error
    const reason = reasonOf(error)
    console.warn("[enterprise] the gateway did not do what was asked", error)
    throw reason === undefined ? error : new AdminRefusal(reason)
  }
}

function preparing(change: AdminChange): Preparing {
  switch (change.kind) {
    case "invite": {
      const { organizationName, expiresAtMs } = change
      return {
        method: "enterprise.createInvite",
        params: { organizationName, expiresAtMs },
      }
    }
    case "withdrawInvite":
      return { method: "enterprise.revokeInvite", params: { invite: change.invite } }
    case "setAdmins":
      return { method: "enterprise.setAdmins", params: { admins: [...change.admins] } }
  }
}

async function commit(
  { organization }: EnterpriseCalls,
  change: AdminChange,
  proof: { readonly ifRevision: number; readonly idToken?: string },
): Promise<AdminAnswer> {
  switch (change.kind) {
    case "invite": {
      const { organizationName, expiresAtMs } = change
      const made = await organization.createEnterpriseInvite({
        organizationName,
        expiresAtMs,
        ...proof,
      })
      return {
        invite: {
          invite: made.invite,
          token: made.token,
          fingerprint: made.fingerprint,
          expiresAtMs: made.expiresAtMs,
        },
      }
    }
    case "withdrawInvite":
      await organization.revokeEnterpriseInvite({ invite: change.invite, ...proof })
      return {}
    case "setAdmins":
      await organization.setEnterpriseAdmins({ admins: [...change.admins], ...proof })
      return {}
  }
}

export function enterpriseAdminGateway({
  connected,
  signIn,
}: {
  connected: () => Promise<EnterpriseCalls>
  signIn: AdminSignIn
}): EnterpriseAdmin {
  const ask = <T>(call: (calls: EnterpriseCalls) => Promise<T>) =>
    told(connected().then(call))
  return {
    invites: () =>
      ask(async ({ organization }) => {
        const { items, complete } = await organization.listEnterpriseInvites()
        return { invites: items, complete }
      }),
    admins: () =>
      ask(async ({ organization }) => {
        const { items, complete } = await organization.listEnterpriseAdmins()
        if (!complete) throw new AdminRefusal("admins_incomplete")
        return items.map((each) => ({
          person: each.person,
          name: each.name,
          organizationName: each.organization?.name ?? null,
        }))
      }),
    people: (query, after) =>
      ask(async ({ organization }) => {
        const asked = query.trim()
        const page = await organization.listEnterprisePeople({
          ...(asked && { query: asked }),
          ...(after !== null && { after }),
        })
        return { people: page.items, after: page.next }
      }),
    inspectInvite: (token) =>
      ask(({ organization }) => organization.getEnterpriseInvite({ token })),
    waitingInvite: () =>
      ask(async ({ organization }) => {
        const { token } = await organization.getEnterpriseWaitingInvite()
        if (token === null) return null
        return { token, invite: await organization.getEnterpriseInvite({ token }) }
      }),
    join: (token) =>
      ask(async ({ organization }) => {
        await organization.joinEnterprise({ token })
      }),
    run: (change, expectedRevision, steps) =>
      ask(async (calls) => {
        const prepared = await calls.organization.prepareEnterpriseChange(
          preparing(change),
        )
        if (prepared.revision !== expectedRevision) throw new AdminRefusal(movedCode)
        const { nonce, issuer, clientId } = prepared
        const idToken =
          nonce === null ? undefined : await signIn({ nonce, issuer, clientId }, steps)
        if (steps.signal.aborted) throw new AdminRefusal(cancelledCode)
        return commit(calls, change, {
          ifRevision: expectedRevision,
          ...(idToken !== undefined && { idToken }),
        })
      }),
  }
}
