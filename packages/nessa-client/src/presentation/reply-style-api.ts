import type { RpcRequester } from "../ports/session-port.js"
import {
  ProductMethod,
  type ReplyStyleChoice,
  type ReplyStyleRole,
  type ReplyStyles,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * How agents talk: the caller's Nessa-level choice for each role, and each
 * channel's own. A level with no choice follows the one above it, and above
 * the Nessa level is Nessa's own plain style.
 */
export type ReplyStyleApi = {
  /** The Nessa level's choices and, with `channelId`, that channel's own. */
  read(channelId?: string): Promise<ReplyStyles>
  /**
   * Save `role`'s style at the Nessa level or for `channelId`; `undefined`
   * removes this level's choice so it follows the level above. Reaches
   * conversations created after it: a conversation keeps the style it
   * started with. Not replayed: read again after an uncertain answer.
   */
  set(
    role: ReplyStyleRole,
    choice: ReplyStyleChoice | undefined,
    channelId?: string,
  ): Promise<ReplyStyles>
}

export function createReplyStyleApi(port: RpcRequester): ReplyStyleApi {
  const session = checkedRequests(port)
  return {
    read: async (channelId) =>
      (await session.request(
        ProductMethod.ReplyStyleRead,
        channelId === undefined ? {} : { channelId },
      )) as ReplyStyles,
    set: async (role, choice, channelId) =>
      (await session.request(ProductMethod.ReplyStyleSet, {
        ...(channelId === undefined ? {} : { channelId }),
        role,
        ...(choice === undefined ? { mode: "default" } : choice),
      })) as ReplyStyles,
  }
}
