import type { CopyChoice } from "../../publish/model/bring"
import { DEFAULT_CHANNEL_ID, parseQualifiedId } from "../../workspace/model/gateway-id"
import { channelOnGateway } from "../../workspace/model/project-join"
import type { Channel } from "../../workspace/model/workspace-index"
import { projectOf } from "./library-ask"
import type { LibraryFolder } from "./library-folders"
import { sameFolder, type LibraryPlace } from "./library-place"

export interface CopyPlaceChoice extends CopyChoice {
  readonly opens: Pick<LibraryPlace, "project" | "folder">
}

const outside: CopyPlaceChoice = {
  id: "library",
  label: "Library",
  place: {},
  opens: { project: null, folder: null },
}

export function copyPlaces(
  folders: readonly LibraryFolder[],
  channels: readonly Channel[],
  gatewayId: string,
): readonly CopyPlaceChoice[] {
  const projects = channels.flatMap((channel) => {
    const channelId = rawChannelOn(channel, gatewayId)
    return channelId === undefined || channelId === DEFAULT_CHANNEL_ID
      ? []
      : [{ project: channel.id, name: channel.name, channelId }]
  })
  const top: CopyPlaceChoice[] = []
  const inside = new Map<string, LibraryFolder[]>(
    projects.map(({ project }) => [project, []]),
  )
  for (const folder of folders) {
    if (folder.gatewayId !== gatewayId) continue
    const project = projectOf(folder, channels)?.id
    const held = project === undefined ? undefined : inside.get(project)
    if (held) held.push(folder)
    else top.push(folderChoice(folder, null, folder.name, "Folders"))
  }
  return [
    outside,
    ...top,
    ...projects.flatMap(({ project, name, channelId }) => [
      {
        id: `project:${project}`,
        label: name,
        section: "Projects",
        place: { channelId },
        opens: { project, folder: null },
      },
      ...(inside.get(project) ?? []).map((folder) =>
        folderChoice(folder, project, `${name} › ${folder.name}`, "Projects"),
      ),
    ]),
  ]
}

export function placeOpen(
  { project, folder }: Pick<LibraryPlace, "project" | "folder">,
  choices: readonly CopyPlaceChoice[],
  channels: readonly Channel[],
  gatewayId: string,
): CopyPlaceChoice | undefined {
  if (folder !== null)
    return choices.find(({ opens }) => sameFolder(opens.folder, folder))
  if (project === null) return outside
  const open = channels.find(({ id }) => id === project)
  if (open && rawChannelOn(open, gatewayId) === DEFAULT_CHANNEL_ID) return outside
  return choices.find(({ opens }) => opens.folder === null && opens.project === project)
}

function rawChannelOn(channel: Channel, gatewayId: string): string | undefined {
  const placed = channelOnGateway(channel, gatewayId)
  return placed === undefined ? undefined : parseQualifiedId(placed).rawId
}

function folderChoice(
  { gatewayId, folderId }: LibraryFolder,
  project: string | null,
  label: string,
  section: string,
): CopyPlaceChoice {
  return {
    id: `folder:${folderId}`,
    label,
    section,
    place: { folderId },
    opens: { project, folder: { gatewayId, folderId } },
  }
}
