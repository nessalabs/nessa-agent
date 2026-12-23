/**
 * The `ChannelSource` over the window's gateway client: `client.channels.create`,
 * with the draft read into the protocol's words (the agent from the model's
 * provider, `approvalMode` from its access) and each refusal mapped by a total
 * table, so a code the protocol adds is a type error here rather than a
 * sentence nobody wrote. An answer that never came, a code this build does not
 * know, or an answer the client's own validation refused is `unavailable`, and
 * is logged. The channel it answers is the index's (`channelFrom`), read with
 * the gateway's `agents.list` as last read; one it cannot read runs no agent
 * the window knows until the next index.
 */
import {
  ChannelErrorCode,
  channelRefusal,
  type AgentsListResult,
  type ChannelApi,
} from "@nessa/client/internal"
import { agentForProvider } from "../../../model/composer-options"
import { ChannelCreationError, type ChannelSource } from "../../application/ports"
import { channelName, type ChannelFailure } from "../../model/channel-draft"
import { channelFrom, gatewayChannelRef } from "./gateway-views"

/** What making a channel asks of the window's gateway client. */
export interface ChannelClient {
  readonly channels: Pick<ChannelApi, "create"> &
    Partial<
      Pick<
        ChannelApi,
        | "setCoordinator"
        | "setDefaults"
        | "setHome"
        | "folderPack"
        | "folderRead"
        | "folderSeed"
        | "icon"
        | "ownerChoices"
        | "ownerPeople"
        | "transfer"
      >
    >
}

/** Every channel code, as what it means to the flow. */
const failures: Record<ChannelErrorCode, ChannelFailure> = {
  [ChannelErrorCode.InvalidRequest]: "invalid",
  [ChannelErrorCode.Forbidden]: "forbidden",
  [ChannelErrorCode.ConversationsNotConfigured]: "unavailable",
  [ChannelErrorCode.ChannelFolderNotFound]: "folder-not-found",
  [ChannelErrorCode.ChannelFolderNotADirectory]: "folder-not-a-directory",
  [ChannelErrorCode.ChannelFolderRefused]: "folder-refused",
  [ChannelErrorCode.ChannelResourceNotFound]: "resource-not-found",
  [ChannelErrorCode.ChannelLimitReached]: "limit",
  [ChannelErrorCode.ChannelRequestConflict]: "conflict",
  [ChannelErrorCode.ChannelStorageUnavailable]: "unavailable",
  [ChannelErrorCode.TemporarilyUnavailable]: "unavailable",
  [ChannelErrorCode.ChannelIssuesSourceNotFound]: "issues-source-not-found",
  [ChannelErrorCode.ChannelIssuesSourceNotConnected]: "issues-source-not-connected",
  [ChannelErrorCode.ChannelIssuesSourceUnauthorized]: "issues-source-unauthorized",
  [ChannelErrorCode.ChannelIssuesSourceUnreachable]: "issues-source-unreachable",
  [ChannelErrorCode.PlaceChanged]: "place-changed",
  [ChannelErrorCode.BoxNotFound]: "box-not-found",
  [ChannelErrorCode.ChannelFolderTooLarge]: "folder-too-large",
  [ChannelErrorCode.ChannelCopyGone]: "copy-lost",
  [ChannelErrorCode.ChannelCopyMismatch]: "copy-lost",
  [ChannelErrorCode.ChannelHoldsIssues]: "holds-issues",
  [ChannelErrorCode.ProfileNotUsable]: "forbidden",
  [ChannelErrorCode.OwnerRequired]: "forbidden",
}

export function channelGateway(options: {
  readonly connected: () => Promise<ChannelClient>
  readonly agents: () => Promise<AgentsListResult>
}): ChannelSource {
  const catalog = () => options.agents().catch(() => undefined)
  async function answered<T>(
    what: string,
    ask: (client: ChannelClient) => Promise<T>,
  ): Promise<T> {
    try {
      return await ask(await options.connected())
    } catch (error) {
      if (error instanceof ChannelCreationError) throw error
      const code = channelRefusal(error)
      if (code !== undefined) throw new ChannelCreationError(failures[code])
      console.error(`${what} got no answer the window knows`, error)
      throw new ChannelCreationError("unavailable")
    }
  }

  return {
    issueSources: true,
    async create(draft, requestId) {
      const name = channelName(draft.name)
      const agent = agentForProvider(draft.model.provider)
      // Checked by the flow before it asks; a draft that is not one is refused here too.
      if (name === null || agent === undefined) throw new ChannelCreationError("invalid")
      try {
        const client = await options.connected()
        const channel = await client.channels.create({
          requestId,
          name,
          ...(draft.folder === null ? {} : { folder: draft.folder }),
          agent,
          model: draft.model.modelId,
          ...(draft.coordinator ? {} : { coordinator: false }),
          approvalMode: draft.access,
          ...(draft.notes.trim() === "" ? {} : { notes: draft.notes }),
          ...(draft.resources.length === 0 ? {} : { resources: [...draft.resources] }),
          ...(draft.issues
            ? { issues: { kind: "github", repository: draft.issues.repository } }
            : {}),
          ...(draft.owner ? { owner: draft.owner } : {}),
          ...(draft.twinOf
            ? {
                twinOf: {
                  gateway: draft.twinOf.gateway,
                  channel: gatewayChannelRef(draft.twinOf.channel),
                  ...(draft.twinOf.coordinator === undefined
                    ? {}
                    : { coordinator: draft.twinOf.coordinator }),
                },
              }
            : {}),
        })
        return channelFrom(channel, await catalog())
      } catch (error) {
        const code = channelRefusal(error)
        if (code !== undefined) throw new ChannelCreationError(failures[code])
        console.error("Making a channel got no answer the window knows", error)
        throw new ChannelCreationError("unavailable")
      }
    },
    async setHome(channelId, expectedVersion, home, requestId) {
      const id = gatewayChannelRef(channelId)
      try {
        const { channels } = await options.connected()
        if (!channels.setHome) throw new ChannelCreationError("unavailable")
        return channelFrom(
          await channels.setHome({
            requestId,
            channelId: id,
            expectedVersion,
            home: home
              ? { box: home.box, channel: gatewayChannelRef(home.channel) }
              : null,
          }),
          await catalog(),
        )
      } catch (error) {
        if (error instanceof ChannelCreationError) throw error
        const code = channelRefusal(error)
        if (code !== undefined) throw new ChannelCreationError(failures[code])
        console.error(
          "Changing where a project runs got no answer the window knows",
          error,
        )
        throw new ChannelCreationError("unavailable")
      }
    },
    async packFolder(channelId, requestId) {
      return answered("Packing a project's folder", async ({ channels }) => {
        if (!channels.folderPack) throw new ChannelCreationError("unavailable")
        const pack = await channels.folderPack({
          requestId,
          channelId: gatewayChannelRef(channelId),
        })
        return { size: pack.size, digest: pack.digest }
      })
    },
    async readPack(channelId, digest, offset) {
      return answered("Reading a project's pack", async ({ channels }) => {
        if (!channels.folderRead) throw new ChannelCreationError("unavailable")
        return channels.folderRead({
          channelId: gatewayChannelRef(channelId),
          digest,
          offset,
        })
      })
    },
    async readIcon(channelId) {
      return answered("Reading a project's icon", async ({ channels }) => {
        if (!channels.icon) return null
        const icon = await channels.icon({ channelId: gatewayChannelRef(channelId) })
        return icon ? `data:${icon.mediaType};base64,${icon.data}` : null
      })
    },
    async seedFolder(channelId, piece, requestId) {
      return answered("Copying a project's folder", async ({ channels }) => {
        if (!channels.folderSeed) throw new ChannelCreationError("unavailable")
        return channels.folderSeed({
          requestId,
          channelId: gatewayChannelRef(channelId),
          digest: piece.digest,
          size: piece.size,
          offset: piece.offset,
          data: piece.data,
        })
      })
    },
    async ownerChoices() {
      return answered("Reading who may own a project", async ({ channels }) => {
        if (!channels.ownerChoices) throw new ChannelCreationError("unavailable")
        const { owners } = await channels.ownerChoices()
        return owners.map(({ owner, name, people }) => ({ owner, name, people }))
      })
    },
    async ownerPeople(_gatewayId, owner) {
      return answered("Reading who can use a project", async ({ channels }) => {
        if (!channels.ownerPeople) throw new ChannelCreationError("unavailable")
        const { people, complete } = await channels.ownerPeople(owner)
        return { people, complete }
      })
    },
    async transferOwner(channelId, to, requestId) {
      await answered("Moving a project to another owner", async ({ channels }) => {
        if (!channels.transfer) throw new ChannelCreationError("unavailable")
        await channels.transfer({
          requestId,
          channelId: gatewayChannelRef(channelId),
          to,
        })
      })
    },
    async setDefaults(channelId, model, requestId) {
      const agent = agentForProvider(model.provider)
      if (agent === undefined) throw new ChannelCreationError("invalid")
      try {
        const { channels } = await options.connected()
        if (!channels.setDefaults) throw new ChannelCreationError("unavailable")
        return channelFrom(
          await channels.setDefaults({
            requestId,
            channelId: gatewayChannelRef(channelId),
            agent,
            model: model.modelId,
          }),
          await catalog(),
        )
      } catch (error) {
        if (error instanceof ChannelCreationError) throw error
        const code = channelRefusal(error)
        if (code !== undefined) throw new ChannelCreationError(failures[code])
        console.error("Changing a project's model got no answer the window knows", error)
        throw new ChannelCreationError("unavailable")
      }
    },
    async setCoordinator(channelId, on, requestId) {
      // The default channel has a coordinator too, named by its own id here.
      const id = gatewayChannelRef(channelId)
      try {
        const { channels } = await options.connected()
        if (!channels.setCoordinator) throw new ChannelCreationError("unavailable")
        return channelFrom(
          await channels.setCoordinator({ requestId, channelId: id, on }),
          await catalog(),
        )
      } catch (error) {
        if (error instanceof ChannelCreationError) throw error
        const code = channelRefusal(error)
        if (code !== undefined) throw new ChannelCreationError(failures[code])
        console.error(
          "Switching a channel's coordinator got no answer the window knows",
          error,
        )
        throw new ChannelCreationError("unavailable")
      }
    },
  }
}
