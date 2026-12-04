import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  PersonErrorCode,
  ProductMethod,
  type PersonRenameResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The names of the caller's organization's people, for an organization admin.
 * Names share the registry revision groups read; a rename from any other
 * revision is refused `revision_conflict` and nothing changes.
 */
export type PeopleApi = {
  rename(
    revision: number,
    principalId: string,
    displayName: string,
  ): Promise<PersonRenameResult>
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
  }
}

const refusals = new Set<string>(Object.values(PersonErrorCode))

/** The typed reason a rename was refused, when it was one this build knows. */
export function personRefusal(error: unknown): PersonErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as PersonErrorCode)
    : undefined
}
