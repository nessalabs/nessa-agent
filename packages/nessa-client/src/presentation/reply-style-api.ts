import type { RpcRequester } from "../application/session-port.js"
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
      replyStyles(
        await session.request(
          ProductMethod.ReplyStyleRead,
          channelId === undefined ? {} : { channelId },
        ),
      ),
    set: async (role, choice, channelId) =>
      replyStyles(
        await session.request(ProductMethod.ReplyStyleSet, {
          ...(channelId === undefined ? {} : { channelId }),
          role,
          ...(choice === undefined ? { mode: "default" } : choice),
        }),
      ),
  }
}

/** What the schema cannot say: a channel's styles come with its id, and only a custom style has text. */
function replyStyles(value: unknown): ReplyStyles {
  const answer = value as ReplyStyles
  const choices = [
    answer.nessa.coordinator,
    answer.nessa.thread,
    answer.channel?.coordinator,
    answer.channel?.thread,
    answer.effective.coordinator,
    answer.effective.thread,
  ]
  if (
    (answer.channelId === undefined) !== (answer.channel === undefined) ||
    choices.some(
      (choice) =>
        (choice !== undefined &&
          (choice.mode === "custom"
            ? choice.text === undefined
            : choice.mode !== "plain" && choice.mode !== "off")) ||
        (choice !== undefined && choice.mode !== "custom" && choice.text !== undefined),
    )
  )
    throw new TypeError("Invalid reply styles")
  return answer
}
