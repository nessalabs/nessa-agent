import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  PersonErrorCode,
  ProductMethod,
  type MembershipRole,
  type PersonInviteResult,
  type PersonInvitesResult,
  type PersonMembershipResult,
  type PersonRenameResult,
} from "../generated/product.js"
import { mismatch, productShape } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"

export type PersonInviteFault = "email" | "displayName"

const inviteFields: readonly PersonInviteFault[] = ["email", "displayName"]

export function personInviteFault(invite: {
  readonly email: string
  readonly displayName?: string
}): PersonInviteFault | undefined {
  const fields = productShape("PersonInviteParams")?.properties ?? {}
  return inviteFields.find((field) => {
    const value = invite[field]
    const shape = fields[field]
    return (
      value !== undefined &&
      shape !== undefined &&
      mismatch(value, shape, field) !== undefined
    )
  })
}

/**
 * The caller's organization's people, for an organization admin.
 *
 * Names share the registry revision groups read; a rename from any other
 * revision is refused `revision_conflict` and nothing changes.
 *
 * `membership` says who decides which people are members and whether
 * admins manage them here. Where it answers `managed: true` (the gateway's
 * own roster, or a member list at a provider the gateway writes to, such as
 * Amazon Cognito), `invite`, `invites`, `withdrawInvite`, `remove`,
 * `restore` and `setRole` work; everywhere else they are refused
 * `membership_managed_by_provider`, because people come and go at the
 * identity provider.
 */
export type PeopleApi = {
  rename(
    revision: number,
    principalId: string,
    displayName: string,
  ): Promise<PersonRenameResult>
  /**
   * Who decides membership here and whether admins manage people here;
   * `source` is absent without an identity provider.
   */
  membership(): Promise<PersonMembershipResult>
  /** Invite an email address; the first person to sign in with it gets `role`. */
  invite(
    email: string,
    role: MembershipRole,
    displayName?: string,
  ): Promise<PersonInviteResult>
  /**
   * One page of the invites nobody has signed in with yet, oldest first.
   * While the answer carries `next`, pass it as `after` to read the page
   * that follows.
   */
  invites(after?: string): Promise<PersonInvitesResult>
  /** Take back a waiting invite. */
  withdrawInvite(inviteId: string): Promise<void>
  /** Remove a person; their open sessions close with `authorization_lost`. */
  remove(principalId: string): Promise<void>
  /** Let a removed person back in as the same principal. */
  restore(principalId: string, role: MembershipRole): Promise<void>
  /** Make a person an admin or a member. */
  setRole(principalId: string, role: MembershipRole): Promise<void>
}

export function createPeopleApi(port: RpcRequester): PeopleApi {
  const session = checkedRequests(port)
  return {
    rename: async (revision, principalId, displayName) =>
      (await session.request(ProductMethod.PersonRename, {
        revision,
        principalId,
        displayName,
      })) as PersonRenameResult,
    membership: async () =>
      (await session.request(
        ProductMethod.PersonMembership,
        {},
      )) as PersonMembershipResult,
    invite: async (email, role, displayName) =>
      (await session.request(ProductMethod.PersonInvite, {
        email,
        role,
        ...(displayName === undefined ? {} : { displayName }),
      })) as PersonInviteResult,
    invites: async (after) =>
      (await session.request(
        ProductMethod.PersonInvites,
        after === undefined ? {} : { after },
      )) as PersonInvitesResult,
    withdrawInvite: async (inviteId) => {
      await session.request(ProductMethod.PersonWithdrawInvite, { inviteId })
    },
    remove: async (principalId) => {
      await session.request(ProductMethod.PersonRemove, { principalId })
    },
    restore: async (principalId, role) => {
      await session.request(ProductMethod.PersonRestore, { principalId, role })
    },
    setRole: async (principalId, role) => {
      await session.request(ProductMethod.PersonSetRole, { principalId, role })
    },
  }
}

const refusals = new Set<string>(Object.values(PersonErrorCode))

/** The typed reason a person method was refused, when it was one this build knows. */
export function personRefusal(error: unknown): PersonErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as PersonErrorCode)
    : undefined
}
