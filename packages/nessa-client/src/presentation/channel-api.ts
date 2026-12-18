import { NessaRpcError } from "../application/rpc-error.js"
import { canonicalBase64 } from "../protocol/passive-read-validate.js"
import type { RpcRequester } from "../application/session-port.js"
import { ChannelErrorCode, ProductMethod, channelRules } from "../generated/product.js"
import type {
  Channel,
  ChannelCreateParams,
  ChannelCreateResult,
  ChannelFolderPack,
  ChannelFolderPackParams,
  ChannelFolderPackResult,
  ChannelFolderReadParams,
  ChannelFolderReadResult,
  ChannelFolderSeedParams,
  ChannelFolderSeedResult,
  ChannelIcon,
  ChannelIconParams,
  ChannelIconResult,
  ChannelListResult,
  ChannelSetCoordinatorParams,
  ChannelSetCoordinatorResult,
  ChannelSetHomeParams,
  ChannelSetHomeResult,
  OwnerChoicesResult,
  OwnerPeopleResult,
  OwnerTransferParams,
  OwnerTransferResult,
  WorkOwner,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

const iconTypes: ReadonlySet<string> = new Set([
  "image/png",
  "image/jpeg",
  "image/svg+xml",
])

/**
 * The person's channels: named places their conversations live in. A channel
 * holds what a new conversation in it starts with (agent, model, approval
 * preset), the folder its agents work in, and notes and files every agent in
 * it is told.
 *
 * `create` is the one call that names a folder. A conversation names its
 * channel by `channelId` (`conversation.create`), never a folder.
 */
export type ChannelApi = {
  /**
   * Make a channel. Without `folder`, the gateway makes one under its own
   * channels folder. Sending the same `requestId` again answers the channel
   * it made; a different channel under it is refused `channel_request_conflict`.
   */
  create(params: ChannelCreateParams): Promise<Channel>
  /**
   * Every one of the caller's channels, the default one first. The gateway
   * answers a page per frame; this reads each page in turn, so `complete` is
   * always true on what it returns.
   */
  list(): Promise<ChannelListResult>
  /**
   * Turn a made channel's coordinator on or off. Off keeps its main
   * conversation and threads; on again, the same `coordinatorConversationId`
   * is its coordinator.
   */
  setCoordinator(params: ChannelSetCoordinatorParams): Promise<Channel>
  /**
   * Choose where a channel's new sessions start: here (`home: null`) or its
   * twin on one of this gateway's Cloud Boxes. Taken only from
   * `expectedVersion`, the `place.version` last read; otherwise refused
   * `place_changed`. A box this gateway does not hold, or holds refused or
   * deleted, is refused `box_not_found`. Sessions already started stay put.
   */
  setHome(params: ChannelSetHomeParams): Promise<Channel>
  /**
   * Give a made channel, with every conversation in it, or a conversation in
   * the default channel, to another owner: the caller or a group they are in
   * (`owner.transfer`). The caller must be in the owner it leaves and the one
   * it goes to. Sending it again finishes a transfer that was cut short.
   */
  transfer(params: OwnerTransferParams): Promise<OwnerTransferResult>
  /**
   * Who the caller may give work to (`owner.choices`): themself, then each
   * group they reach, deepest first, each with how many people reach it.
   * The gateway reads the same closure `create` and `transfer` are admitted
   * by, so a group it does not list is one they refuse.
   */
  ownerChoices(): Promise<OwnerChoicesResult>
  /**
   * The people who reach work `owner` owns (`owner.people`), the caller
   * first. An owner `ownerChoices` does not list is refused `forbidden`.
   */
  ownerPeople(owner: WorkOwner): Promise<OwnerPeopleResult>
  folderPack(params: ChannelFolderPackParams): Promise<ChannelFolderPack>
  folderRead(params: ChannelFolderReadParams): Promise<Uint8Array>
  folderSeed(
    params: Omit<ChannelFolderSeedParams, "data"> & { readonly data: Uint8Array },
  ): Promise<ChannelFolderSeedResult>
  /**
   * The picture the channel's folder and resources most likely use as the
   * project's own icon, fitted to 128 px, or null when they hold none.
   */
  icon(params: ChannelIconParams): Promise<ChannelIcon | null>
}

export function createChannelApi(port: RpcRequester): ChannelApi {
  const session = checkedRequests(port)
  return {
    create: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelCreate,
        params,
      )) as ChannelCreateResult
      return channel(answer.channel, "Invalid channel create response")
    },
    setCoordinator: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelSetCoordinator,
        params,
      )) as ChannelSetCoordinatorResult
      return channel(answer.channel, "Invalid channel coordinator response")
    },
    setHome: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelSetHome,
        params,
      )) as ChannelSetHomeResult
      return channel(answer.channel, "Invalid channel home response")
    },
    transfer: async (params) =>
      (await session.request(ProductMethod.OwnerTransfer, params)) as OwnerTransferResult,
    ownerChoices: async () =>
      (await session.request(ProductMethod.OwnerChoices, {})) as OwnerChoicesResult,
    ownerPeople: async (owner) =>
      (await session.request(ProductMethod.OwnerPeople, { owner })) as OwnerPeopleResult,
    folderPack: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelFolderPack,
        params,
      )) as ChannelFolderPackResult
      return answer.pack
    },
    folderRead: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelFolderRead,
        params,
      )) as ChannelFolderReadResult
      try {
        return canonicalBase64(answer.data, channelRules.copyChunkBytes, true)
      } catch {
        throw new Error("Invalid channel read response")
      }
    },
    icon: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChannelIcon,
        params,
      )) as ChannelIconResult
      const icon = answer.icon
      if (icon === null) return null
      if (!iconTypes.has(icon.mediaType) || typeof icon.data !== "string")
        throw new Error("Invalid channel icon response")
      return icon
    },
    folderSeed: async (params) => {
      if (params.data.length > channelRules.copyChunkBytes)
        throw new Error("A copy piece is too big")
      const answer = (await session.request(ProductMethod.ChannelFolderSeed, {
        ...params,
        data: toBase64(params.data),
      })) as ChannelFolderSeedResult
      if (answer.received > params.size) throw new Error("Invalid channel seed response")
      return { received: answer.received, seeded: answer.seeded }
    },
    list: async () => {
      const channels: Channel[] = []
      let after: string | undefined
      // Each page past the first holds at least one channel the last did not,
      // so the walk ends within the most channels an owner may make.
      for (let page = 0; page <= MAX_CHANNEL_PAGES; page += 1) {
        const listed = listPage(
          await session.request(
            ProductMethod.ChannelList,
            after === undefined ? {} : { after },
          ),
        )
        channels.push(...listed.channels)
        if (listed.complete) return { channels, complete: true }
        if (listed.cursor === undefined || listed.cursor === after)
          throw new Error("Invalid channel list response")
        after = listed.cursor
      }
      throw new Error("Invalid channel list response")
    },
  }
}

/** One stored channel per page at least, after the default one. */
const MAX_CHANNEL_PAGES = channelRules.maxChannels + 1

function listPage(value: unknown): ChannelListResult {
  const answer = value as ChannelListResult
  // A cursor is there exactly when the page is cut.
  if (answer.complete === (answer.cursor !== undefined))
    throw new Error("Invalid channel list response")
  return {
    channels: answer.channels.map((item) =>
      channel(item, "Invalid channel list response"),
    ),
    complete: answer.complete,
    ...(answer.cursor === undefined ? {} : { cursor: answer.cursor }),
  }
}

const refusals = new Set<string>(Object.values(ChannelErrorCode))

/** The typed reason a channel call was refused, when it was one this build knows. */
export function channelRefusal(error: unknown): ChannelErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as ChannelErrorCode)
    : undefined
}

function toBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let index = 0; index < bytes.length; index += 0x8000)
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000))
  return btoa(binary)
}

/** What the schema cannot say about a channel: its twins are in box order, and its home box is one of them. */
function channel(value: Channel, invalid: string): Channel {
  const twins = value.place.twins
  if (
    twins.some((twin, index) => index > 0 && (twins[index - 1]?.box ?? "") >= twin.box) ||
    (value.place.homeBox !== null &&
      !twins.some((twin) => twin.box === value.place.homeBox))
  )
    throw new Error(invalid)
  return value
}
