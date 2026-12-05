import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type RemoteCredentialResult,
  type RemoteGateway,
  type RemoteListResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type RemoteApi = {
  list(): Promise<RemoteListResult>
  credential(id: string): Promise<string>
  remove(id: string): Promise<RemoteGateway>
}

export function createRemoteApi(port: RpcRequester): RemoteApi {
  const session = checkedRequests(port)
  return {
    list: async () =>
      (await session.request(ProductMethod.RemoteList, {})) as RemoteListResult,
    credential: async (id) => {
      const answer = (await session.request(ProductMethod.RemoteCredential, {
        id,
      })) as RemoteCredentialResult
      if (answer.id !== id) throw new TypeError("remote.credential answered another id")
      return answer.credential
    },
    remove: async (id) => {
      const answer = (await session.request(ProductMethod.RemoteRemove, {
        id,
      })) as RemoteGateway
      if (answer.id !== id) throw new TypeError("remote.remove answered another id")
      return answer
    },
  }
}
