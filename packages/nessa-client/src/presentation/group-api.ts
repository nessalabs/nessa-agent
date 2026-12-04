import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  GroupErrorCode,
  ProductMethod,
  type GroupChangeResult,
  type GroupListResult,
  type GroupMembersResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The caller's organization's groups, for an organization admin. Groups nest
 * under one root group, at most 8 deep. Every change names the `revision` the
 * caller last read; a change from any other revision is refused
 * `revision_conflict` and nothing changes, so a change is never replayed:
 * list again and decide. The root holds every person; its members never change.
 */
export type GroupApi = {
  /** The live groups, the root first, read at one revision. */
  list(): Promise<GroupListResult>
  /** One live group's direct members. */
  members(groupId: string): Promise<GroupMembersResult>
  create(revision: number, parentId: string, name: string): Promise<GroupChangeResult>
  rename(revision: number, groupId: string, name: string): Promise<GroupChangeResult>
  move(revision: number, groupId: string, parentId: string): Promise<GroupChangeResult>
  /** Refused while the group has child groups or owns work, and for the root. */
  delete(revision: number, groupId: string): Promise<GroupChangeResult>
  addMember(
    revision: number,
    groupId: string,
    membershipId: string,
  ): Promise<GroupChangeResult>
  removeMember(
    revision: number,
    groupId: string,
    membershipId: string,
  ): Promise<GroupChangeResult>
}

export function createGroupApi(port: RpcRequester): GroupApi {
  const session = checkedRequests(port)
  const change = async (method: string, params: Record<string, unknown>) =>
    (await session.request(method, params)) as GroupChangeResult
  return {
    list: async () =>
      (await session.request(ProductMethod.GroupList, {})) as GroupListResult,
    members: async (groupId) =>
      (await session.request(ProductMethod.GroupMembers, {
        groupId,
      })) as GroupMembersResult,
    create: (revision, parentId, name) =>
      change(ProductMethod.GroupCreate, { revision, parentId, name }),
    rename: (revision, groupId, name) =>
      change(ProductMethod.GroupRename, { revision, groupId, name }),
    move: (revision, groupId, parentId) =>
      change(ProductMethod.GroupMove, { revision, groupId, parentId }),
    delete: (revision, groupId) =>
      change(ProductMethod.GroupDelete, { revision, groupId }),
    addMember: (revision, groupId, membershipId) =>
      change(ProductMethod.GroupAddMember, { revision, groupId, membershipId }),
    removeMember: (revision, groupId, membershipId) =>
      change(ProductMethod.GroupRemoveMember, { revision, groupId, membershipId }),
  }
}

const refusals = new Set<string>(Object.values(GroupErrorCode))

/** The typed reason a group call was refused, when it was one this build knows. */
export function groupRefusal(error: unknown): GroupErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as GroupErrorCode)
    : undefined
}
