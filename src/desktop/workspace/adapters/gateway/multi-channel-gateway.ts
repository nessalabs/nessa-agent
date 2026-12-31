import {
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
  type GatewayConnectionState,
} from "../../model/gateway-id"
import type { ChannelDraft } from "../../model/channel-draft"
import type { Channel, ModelRef } from "../../model/workspace-index"
import { ChannelCreationError, type ChannelSource } from "../../application/ports"

export interface ManagedChannelGateway {
  readonly gatewayId: string
  readonly status: GatewayConnectionState
  readonly channels: ChannelSource
}

export interface MultiGatewayChannelBacking {
  entry(gatewayId: string): ManagedChannelGateway | undefined
}

function qualifyChannel(gatewayId: string, channel: Channel): Channel {
  if (gatewayId === LOCAL_GATEWAY_ID) {
    return { ...channel, gatewayId: LOCAL_GATEWAY_ID }
  }
  return {
    ...channel,
    id: qualifyEntityId(gatewayId, channel.id),
    sectionId: qualifyEntityId(gatewayId, channel.sectionId),
    gatewayId,
    coordinatorConversationId:
      channel.coordinatorConversationId !== undefined
        ? qualifyEntityId(gatewayId, channel.coordinatorConversationId)
        : undefined,
  }
}

export function multiChannelGateway(backing: MultiGatewayChannelBacking): ChannelSource {
  function resolveGateway(gatewayId: string): ManagedChannelGateway {
    const gateway = backing.entry(gatewayId)
    if (!gateway) {
      throw new ChannelCreationError("unavailable")
    }
    if (
      gateway.gatewayId !== LOCAL_GATEWAY_ID &&
      (gateway.status === "auth-refused" ||
        gateway.status === "disconnected" ||
        gateway.status === "refused")
    ) {
      throw new ChannelCreationError("unavailable")
    }
    return gateway
  }

  return {
    issueSources: true,
    async create(draft: ChannelDraft, requestId: string): Promise<Channel> {
      const targetGatewayId = draft.gatewayId ?? LOCAL_GATEWAY_ID
      const gateway = resolveGateway(targetGatewayId)
      const created = await gateway.channels.create(draft, requestId)
      return qualifyChannel(gateway.gatewayId, created)
    },

    async setHome(channelId, expectedVersion, home, requestId): Promise<Channel> {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.setHome) throw new ChannelCreationError("unavailable")
      const updated = await gateway.channels.setHome(
        rawId,
        expectedVersion,
        home,
        requestId,
      )
      return qualifyChannel(gateway.gatewayId, updated)
    },

    async packFolder(channelId, requestId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.packFolder) throw new ChannelCreationError("unavailable")
      return gateway.channels.packFolder(rawId, requestId)
    },

    async readPack(channelId, digest, offset) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.readPack) throw new ChannelCreationError("unavailable")
      return gateway.channels.readPack(rawId, digest, offset)
    },

    async readIcon(channelId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.readIcon) return null
      return gateway.channels.readIcon(rawId)
    },

    async branches(channelId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.branches) return null
      return gateway.channels.branches(rawId)
    },

    async seedFolder(channelId, piece, requestId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.seedFolder) throw new ChannelCreationError("unavailable")
      return gateway.channels.seedFolder(rawId, piece, requestId)
    },

    async ownerChoices(gatewayId) {
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.ownerChoices) throw new ChannelCreationError("unavailable")
      return gateway.channels.ownerChoices(gatewayId)
    },

    async ownerPeople(gatewayId, owner) {
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.ownerPeople) throw new ChannelCreationError("unavailable")
      return gateway.channels.ownerPeople(gatewayId, owner)
    },

    async transferOwner(channelId, to, requestId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.transferOwner) throw new ChannelCreationError("unavailable")
      await gateway.channels.transferOwner(rawId, to, requestId)
    },

    async setDefaults(
      channelId: string,
      model: ModelRef,
      requestId: string,
    ): Promise<Channel> {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.setDefaults) throw new ChannelCreationError("unavailable")
      const updated = await gateway.channels.setDefaults(rawId, model, requestId)
      return qualifyChannel(gateway.gatewayId, updated)
    },

    async setOwnBranches(channelId, on, requestId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const gateway = resolveGateway(gatewayId)
      if (!gateway.channels.setOwnBranches) throw new ChannelCreationError("unavailable")
      const updated = await gateway.channels.setOwnBranches(rawId, on, requestId)
      return qualifyChannel(gateway.gatewayId, updated)
    },

    async stepAgents(channelId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const { channels } = resolveGateway(gatewayId)
      if (!channels.stepAgents) throw new ChannelCreationError("unavailable")
      return channels.stepAgents(rawId)
    },

    async setStepAgents(channelId, change, requestId) {
      const { gatewayId, rawId } = parseQualifiedId(channelId)
      const { channels } = resolveGateway(gatewayId)
      if (!channels.setStepAgents) throw new ChannelCreationError("unavailable")
      return channels.setStepAgents(rawId, change, requestId)
    },
  }
}
