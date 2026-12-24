import {
  ProjectErrorCode,
  fromBase64,
  refusalAmong,
  toBase64,
  type AgentsListResult,
  type Project,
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

const channelRefusal = refusalAmong(ProjectErrorCode)

const failures: Record<ProjectErrorCode, ChannelFailure> = {
  [ProjectErrorCode.InvalidRequest]: "invalid",
  [ProjectErrorCode.NotAllowed]: "not_allowed",
  [ProjectErrorCode.NotSupported]: "unavailable",
  [ProjectErrorCode.ProjectFolderNotFound]: "folder-not-found",
  [ProjectErrorCode.ProjectFolderNotADirectory]: "folder-not-a-directory",
  [ProjectErrorCode.ProjectFolderRefused]: "folder-refused",
  [ProjectErrorCode.ProjectResourceNotFound]: "resource-not-found",
  [ProjectErrorCode.ProjectLimitReached]: "limit",
  [ProjectErrorCode.RequestReused]: "conflict",
  [ProjectErrorCode.Unavailable]: "unavailable",
  [ProjectErrorCode.Busy]: "unavailable",
  [ProjectErrorCode.ProjectIssuesSourceNotFound]: "issues-source-not-found",
  [ProjectErrorCode.ProjectIssuesSourceNotConnected]: "issues-source-not-connected",
  [ProjectErrorCode.ProjectIssuesSourceUnauthorized]: "issues-source-unauthorized",
  [ProjectErrorCode.ProjectIssuesSourceUnreachable]: "issues-source-unreachable",
  [ProjectErrorCode.RevisionMoved]: "place-changed",
  [ProjectErrorCode.BoxNotFound]: "box-not-found",
  [ProjectErrorCode.ProjectFolderTooLarge]: "folder-too-large",
  [ProjectErrorCode.FolderPackGone]: "copy-lost",
  [ProjectErrorCode.FolderPackMismatch]: "copy-lost",
  [ProjectErrorCode.ProjectHoldsIssues]: "holds-issues",
  [ProjectErrorCode.ProfileNotUsable]: "not_allowed",
  [ProjectErrorCode.OwnerRequired]: "not_allowed",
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
    ask: (projects: ChannelCalls["projects"]) => Promise<{ readonly channel: Project }>,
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
                    project: gatewayChannelRef(draft.twinOf.channel),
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
            projectId: gatewayChannelRef(channelId),
            ifRevision: expectedVersion,
            home: home
              ? { box: home.box, project: gatewayChannelRef(home.channel) }
              : null,
          },
          { requestId },
        ),
      ),
    packFolder: (channelId, requestId) =>
      answered("Packing a project's folder", async ({ projects }) => {
        const { pack } = await projects.packFolder(
          { projectId: gatewayChannelRef(channelId) },
          { requestId },
        )
        return { size: pack.size, digest: pack.digest }
      }),
    readPack: (channelId, digest, offset) =>
      answered("Reading a project's pack", async ({ projects }) => {
        const { data } = await projects.readFolderPack({
          projectId: gatewayChannelRef(channelId),
          digest,
          offset,
        })
        return fromBase64(data)
      }),
    readIcon: (channelId) =>
      answered("Reading a project's icon", async ({ projects }) => {
        const { icon } = await projects.getIcon({
          projectId: gatewayChannelRef(channelId),
        })
        return icon ? `data:${icon.mediaType};base64,${icon.data}` : null
      }),
    seedFolder: (channelId, piece, requestId) =>
      answered("Copying a project's folder", async ({ projects }) => {
        const { received, seeded } = await projects.writeFolderPack(
          {
            projectId: gatewayChannelRef(channelId),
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
        const { items: owners } = await organization.listOwners()
        return owners.map(({ owner, name, people }) => ({ owner, name, people }))
      }),
    ownerPeople: (_gatewayId, owner) =>
      answered("Reading who can use a project", async ({ organization }) => {
        const { items: people, complete } = await organization.listOwnerPeople({ owner })
        return { people, complete }
      }),
    transferOwner: (channelId, to, requestId) =>
      answered("Moving a project to another owner", async ({ organization }) => {
        await organization.setOwner(
          { projectId: gatewayChannelRef(channelId), to },
          { requestId },
        )
      }),
    async setDefaults(channelId, model, requestId) {
      const agent = agentForProvider(model.provider)
      if (agent === undefined) throw new ChannelCreationError("invalid")
      return changed("Changing a project's model", (projects) =>
        projects.setDefaults(
          { projectId: gatewayChannelRef(channelId), agent, model: model.modelId },
          { requestId },
        ),
      )
    },
    setCoordinator: (channelId, on, requestId) =>
      changed("Switching a channel's coordinator", (projects) =>
        projects.setCoordinator(
          { projectId: gatewayChannelRef(channelId), on },
          { requestId },
        ),
      ),
  }
}
