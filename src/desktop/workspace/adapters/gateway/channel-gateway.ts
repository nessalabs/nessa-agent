import {
  ChannelErrorCode,
  fromBase64,
  refusalAmong,
  toBase64,
  type AgentsListResult,
  type Channel,
  type ClientGroups,
} from "@nessa/client/internal"
import { agentForProvider } from "../../../model/composer-options"
import { ChannelCreationError, type ChannelSource } from "../../application/ports"
import { channelName, type ChannelFailure } from "../../model/channel-draft"
import { channelFrom, gatewayChannelRef } from "./gateway-views"

export type ChannelCalls = {
  readonly projects: Pick<
    ClientGroups["projects"],
    | "create"
    | "setCoordinator"
    | "setDefaults"
    | "setHome"
    | "packFolder"
    | "readFolderPack"
    | "writeFolderPack"
    | "getIcon"
  >
  readonly organization: Pick<
    ClientGroups["organization"],
    "listOwners" | "listOwnerPeople" | "setOwner"
  >
}

const channelRefusal = refusalAmong(ChannelErrorCode)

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
  readonly connected: () => Promise<ChannelCalls>
  readonly agents: () => Promise<AgentsListResult>
}): ChannelSource {
  const catalog = () => options.agents().catch(() => undefined)
  async function answered<T>(
    what: string,
    ask: (calls: ChannelCalls) => Promise<T>,
  ): Promise<T> {
    try {
      return await ask(await options.connected())
    } catch (error) {
      const code = channelRefusal(error)
      if (code !== undefined) throw new ChannelCreationError(failures[code])
      console.error(`${what} got no answer the window knows`, error)
      throw new ChannelCreationError("unavailable")
    }
  }
  const changed = (
    what: string,
    ask: (projects: ChannelCalls["projects"]) => Promise<{ readonly channel: Channel }>,
  ) =>
    answered(what, async ({ projects }) =>
      channelFrom((await ask(projects)).channel, await catalog()),
    )

  return {
    issueSources: true,
    async create(draft, requestId) {
      const name = channelName(draft.name)
      const agent = agentForProvider(draft.model.provider)
      if (name === null || agent === undefined) throw new ChannelCreationError("invalid")
      return changed("Making a channel", (projects) =>
        projects.create(
          {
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
          },
          { requestId },
        ),
      )
    },
    setHome: (channelId, expectedVersion, home, requestId) =>
      changed("Changing where a project runs", (projects) =>
        projects.setHome(
          {
            channelId: gatewayChannelRef(channelId),
            expectedVersion,
            home: home
              ? { box: home.box, channel: gatewayChannelRef(home.channel) }
              : null,
          },
          { requestId },
        ),
      ),
    packFolder: (channelId, requestId) =>
      answered("Packing a project's folder", async ({ projects }) => {
        const { pack } = await projects.packFolder(
          { channelId: gatewayChannelRef(channelId) },
          { requestId },
        )
        return { size: pack.size, digest: pack.digest }
      }),
    readPack: (channelId, digest, offset) =>
      answered("Reading a project's pack", async ({ projects }) => {
        const { data } = await projects.readFolderPack({
          channelId: gatewayChannelRef(channelId),
          digest,
          offset,
        })
        return fromBase64(data)
      }),
    readIcon: (channelId) =>
      answered("Reading a project's icon", async ({ projects }) => {
        const { icon } = await projects.getIcon({
          channelId: gatewayChannelRef(channelId),
        })
        return icon ? `data:${icon.mediaType};base64,${icon.data}` : null
      }),
    seedFolder: (channelId, piece, requestId) =>
      answered("Copying a project's folder", async ({ projects }) => {
        const { received, seeded } = await projects.writeFolderPack(
          {
            channelId: gatewayChannelRef(channelId),
            digest: piece.digest,
            size: piece.size,
            offset: piece.offset,
            data: toBase64(piece.data),
          },
          { requestId },
        )
        return { received, seeded }
      }),
    ownerChoices: () =>
      answered("Reading who may own a project", async ({ organization }) => {
        const { owners } = await organization.listOwners()
        return owners.map(({ owner, name, people }) => ({ owner, name, people }))
      }),
    ownerPeople: (_gatewayId, owner) =>
      answered("Reading who can use a project", async ({ organization }) => {
        const { people, complete } = await organization.listOwnerPeople({ owner })
        return { people, complete }
      }),
    transferOwner: (channelId, to, requestId) =>
      answered("Moving a project to another owner", async ({ organization }) => {
        await organization.setOwner(
          { channelId: gatewayChannelRef(channelId), to },
          { requestId },
        )
      }),
    async setDefaults(channelId, model, requestId) {
      const agent = agentForProvider(model.provider)
      if (agent === undefined) throw new ChannelCreationError("invalid")
      return changed("Changing a project's model", (projects) =>
        projects.setDefaults(
          { channelId: gatewayChannelRef(channelId), agent, model: model.modelId },
          { requestId },
        ),
      )
    },
    setCoordinator: (channelId, on, requestId) =>
      changed("Switching a channel's coordinator", (projects) =>
        projects.setCoordinator(
          { channelId: gatewayChannelRef(channelId), on },
          { requestId },
        ),
      ),
  }
}
