import { NessaRpcError } from "../application/rpc-error.js"
import { canonicalBase64 } from "../protocol/passive-read-validate.js"
import type { RpcRequester } from "../application/session-port.js"
import { ChannelErrorCode, ProductMethod, channelRules } from "../generated/product.js"
import type {
  ApprovalMode,
  Channel,
  ChannelCreateParams,
  ChannelFolderPack,
  ChannelFolderPackParams,
  ChannelFolderReadParams,
  ChannelFolderSeedParams,
  ChannelFolderSeedResult,
  ChannelListResult,
  ChannelPlace,
  ChannelSetCoordinatorParams,
  ChannelSetHomeParams,
  ChannelTwin,
  ChannelTwinOf,
} from "../generated/product.js"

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
   * Pack a channel's folder to copy it into its twin on a Cloud Box. The pack
   * replaces the channel's last one; too big even without `.git` is refused
   * `channel_folder_too_large`.
   */
  folderPack(params: ChannelFolderPackParams): Promise<ChannelFolderPack>
  /**
   * One piece of the channel's last pack, from `offset`, as bytes: empty at
   * its end. A digest that is not the last pack's is refused `channel_copy_gone`.
   */
  folderRead(params: ChannelFolderReadParams): Promise<Uint8Array>
  /**
   * Take one piece of a pack into a twin's folder, in order. Answers where
   * the staged bytes end, and whether the copy has landed.
   */
  folderSeed(
    params: Omit<ChannelFolderSeedParams, "data"> & { readonly data: Uint8Array },
  ): Promise<ChannelFolderSeedResult>
}

export function createChannelApi(session: RpcRequester): ChannelApi {
  return {
    create: async (params) => {
      const answer = await session.request(ProductMethod.ChannelCreate, params)
      if (
        !isRecord(answer) ||
        !onlyKeys(
          answer,
          Object.hasOwn(answer, "issues") ? ["channel", "issues"] : ["channel"],
        )
      )
        throw new Error("Invalid channel create response")
      return channel(answer.channel, "Invalid channel create response")
    },
    setCoordinator: async (params) => {
      const answer = await session.request(ProductMethod.ChannelSetCoordinator, params)
      if (!isRecord(answer) || !onlyKeys(answer, ["channel"]))
        throw new Error("Invalid channel coordinator response")
      return channel(answer.channel, "Invalid channel coordinator response")
    },
    setHome: async (params) => {
      const answer = await session.request(ProductMethod.ChannelSetHome, params)
      if (!isRecord(answer) || !onlyKeys(answer, ["channel"]))
        throw new Error("Invalid channel home response")
      return channel(answer.channel, "Invalid channel home response")
    },
    folderPack: async (params) => {
      const answer = await session.request(ProductMethod.ChannelFolderPack, params)
      if (
        !isRecord(answer) ||
        !onlyKeys(answer, ["pack"]) ||
        !isRecord(answer.pack) ||
        !onlyKeys(answer.pack, ["size", "digest", "history"]) ||
        !Number.isSafeInteger(answer.pack.size) ||
        (answer.pack.size as number) < 1 ||
        (answer.pack.size as number) > channelRules.maxCopyBytes ||
        typeof answer.pack.digest !== "string" ||
        !DIGEST.test(answer.pack.digest) ||
        typeof answer.pack.history !== "boolean"
      )
        throw new Error("Invalid channel pack response")
      return {
        size: answer.pack.size as number,
        digest: answer.pack.digest,
        history: answer.pack.history,
      }
    },
    folderRead: async (params) => {
      const answer = await session.request(ProductMethod.ChannelFolderRead, params)
      if (!isRecord(answer) || !onlyKeys(answer, ["data"]))
        throw new Error("Invalid channel read response")
      try {
        return canonicalBase64(answer.data, channelRules.copyChunkBytes, true)
      } catch {
        throw new Error("Invalid channel read response")
      }
    },
    folderSeed: async (params) => {
      if (params.data.length > channelRules.copyChunkBytes)
        throw new Error("A copy piece is too big")
      const answer = await session.request(ProductMethod.ChannelFolderSeed, {
        ...params,
        data: toBase64(params.data),
      })
      if (
        !isRecord(answer) ||
        !onlyKeys(answer, ["received", "seeded"]) ||
        !Number.isSafeInteger(answer.received) ||
        (answer.received as number) < 0 ||
        (answer.received as number) > params.size ||
        typeof answer.seeded !== "boolean"
      )
        throw new Error("Invalid channel seed response")
      return { received: answer.received as number, seeded: answer.seeded }
    },
    list: async () => {
      const channels: Channel[] = []
      let after: string | undefined
      // Each page past the first holds at least one channel the last did not,
      // so the walk ends within the most channels an owner may make.
      for (let page = 0; page <= MAX_CHANNEL_PAGES; page += 1) {
        const answer = await session.request(
          ProductMethod.ChannelList,
          after === undefined ? {} : { after },
        )
        const listed = listPage(answer)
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

function listPage(answer: unknown): ChannelListResult {
  if (
    !isRecord(answer) ||
    !onlyKeys(
      answer,
      Object.hasOwn(answer, "cursor")
        ? ["channels", "complete", "cursor"]
        : ["channels", "complete"],
    ) ||
    !Array.isArray(answer.channels) ||
    typeof answer.complete !== "boolean" ||
    // A cursor is there exactly when the page is cut, and names a made channel.
    answer.complete === Object.hasOwn(answer, "cursor") ||
    (Object.hasOwn(answer, "cursor") &&
      (typeof answer.cursor !== "string" || !MADE_CHANNEL_ID.test(answer.cursor)))
  )
    throw new Error("Invalid channel list response")
  return {
    channels: answer.channels.map((value) =>
      channel(value, "Invalid channel list response"),
    ),
    complete: answer.complete,
    ...(typeof answer.cursor === "string" ? { cursor: answer.cursor } : {}),
  }
}

const refusals = new Set<string>(Object.values(ChannelErrorCode))

/** The typed reason a channel call was refused, when it was one this build knows. */
export function channelRefusal(error: unknown): ChannelErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as ChannelErrorCode)
    : undefined
}

const CHANNEL_KEYS = [
  "channelId",
  "name",
  "folder",
  "folderMade",
  "agent",
  "model",
  "approvalMode",
  "notes",
  "createdAtMs",
  "coordinatorConversationId",
  "coordinatorOn",
  "place",
  "twinOf",
] as const
const PLACE_KEYS = ["version", "homeBox", "twins"] as const
const TWIN_KEYS = ["box", "channel"] as const
const TWIN_OF_KEYS = ["gateway", "channel"] as const
const BOX_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/
const UUID = BOX_ID
const MODES = new Set<string>(["ask", "auto", "full"])
const CHANNEL_ID = /^(default|ch_[a-z2-7]{10})$/
const MADE_CHANNEL_ID = /^ch_[a-z2-7]{10}$/
const DIGEST = /^sha256:[0-9a-f]{64}$/
function toBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let index = 0; index < bytes.length; index += 0x8000)
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000))
  return btoa(binary)
}

function channel(value: unknown, invalid: string): Channel {
  if (!isRecord(value) || !onlyKeys(value, CHANNEL_KEYS)) throw new Error(invalid)
  const nullableText = (field: unknown) => field === null || typeof field === "string"
  if (
    !nullableText(value.coordinatorConversationId) ||
    typeof value.coordinatorOn !== "boolean" ||
    typeof value.channelId !== "string" ||
    !CHANNEL_ID.test(value.channelId) ||
    typeof value.name !== "string" ||
    typeof value.folder !== "string" ||
    typeof value.folderMade !== "boolean" ||
    !nullableText(value.agent) ||
    !nullableText(value.model) ||
    typeof value.approvalMode !== "string" ||
    !MODES.has(value.approvalMode) ||
    typeof value.notes !== "string" ||
    !Number.isSafeInteger(value.createdAtMs) ||
    (value.createdAtMs as number) < 0
  )
    throw new Error(invalid)
  const place = channelPlace(value.place, invalid)
  const twinOf = value.twinOf === null ? null : channelTwinOf(value.twinOf, invalid)
  return {
    channelId: value.channelId,
    name: value.name,
    folder: value.folder,
    folderMade: value.folderMade,
    agent: value.agent as string | null,
    model: value.model as string | null,
    approvalMode: value.approvalMode as ApprovalMode,
    notes: value.notes,
    createdAtMs: value.createdAtMs as number,
    coordinatorConversationId: value.coordinatorConversationId as string | null,
    coordinatorOn: value.coordinatorOn,
    place,
    twinOf,
  }
}

function channelPlace(value: unknown, invalid: string): ChannelPlace {
  if (
    !isRecord(value) ||
    !onlyKeys(value, PLACE_KEYS) ||
    !Number.isSafeInteger(value.version) ||
    (value.version as number) < 0 ||
    !(
      value.homeBox === null ||
      (typeof value.homeBox === "string" && BOX_ID.test(value.homeBox))
    ) ||
    !Array.isArray(value.twins) ||
    value.twins.length > channelRules.maxTwins
  )
    throw new Error(invalid)
  const twins = value.twins.map((twin) => channelTwin(twin, invalid))
  if (
    twins.some((twin, index) => index > 0 && (twins[index - 1]?.box ?? "") >= twin.box) ||
    (value.homeBox !== null && !twins.some((twin) => twin.box === value.homeBox))
  )
    throw new Error(invalid)
  return { version: value.version as number, homeBox: value.homeBox, twins }
}

function channelTwin(value: unknown, invalid: string): ChannelTwin {
  if (
    !isRecord(value) ||
    !onlyKeys(value, TWIN_KEYS) ||
    typeof value.box !== "string" ||
    !BOX_ID.test(value.box) ||
    typeof value.channel !== "string" ||
    !MADE_CHANNEL_ID.test(value.channel)
  )
    throw new Error(invalid)
  return { box: value.box, channel: value.channel }
}

function channelTwinOf(value: unknown, invalid: string): ChannelTwinOf {
  if (
    !isRecord(value) ||
    !onlyKeys(
      value,
      Object.hasOwn(value, "coordinator")
        ? [...TWIN_OF_KEYS, "coordinator"]
        : TWIN_OF_KEYS,
    ) ||
    typeof value.gateway !== "string" ||
    value.gateway.length === 0 ||
    new TextEncoder().encode(value.gateway).length > channelRules.maxTwinGatewayBytes ||
    typeof value.channel !== "string" ||
    !CHANNEL_ID.test(value.channel) ||
    (Object.hasOwn(value, "coordinator") &&
      (typeof value.coordinator !== "string" || !UUID.test(value.coordinator)))
  )
    throw new Error(invalid)
  return {
    gateway: value.gateway,
    channel: value.channel,
    ...(typeof value.coordinator === "string" ? { coordinator: value.coordinator } : {}),
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value)
}

function onlyKeys(value: Record<string, unknown>, keys: readonly string[]): boolean {
  return (
    Object.keys(value).every((key) => keys.includes(key)) &&
    keys.every((key) => Object.hasOwn(value, key))
  )
}
