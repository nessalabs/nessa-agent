import type { StandInPorts } from "../../../cloud/adapters/in-memory/stand-in"
import { LOCAL_GATEWAY_ID } from "../../../workspace/model/gateway-id"
import { tripArtifacts } from "../../../workspace/sample"
import {
  inMemoryFolders,
  type FoldersArtifacts,
  type InMemoryFolders,
} from "./in-memory-folders"

export function sampleFolders(
  ports: StandInPorts,
  artifacts: FoldersArtifacts,
): InMemoryFolders {
  const gatewayId = LOCAL_GATEWAY_ID
  return inMemoryFolders(
    {
      folders: [
        { gatewayId, folderId: "team", name: "Team", reach: "own" },
        { gatewayId, folderId: "games", name: "Games", reach: "own" },
        {
          gatewayId,
          folderId: "lisbon",
          name: "Lisbon",
          reach: "own",
          channelId: "trips",
        },
      ],
      holds: [
        {
          artifact: { gatewayId, artifactId: tripArtifacts.standup },
          folderId: "team",
        },
        {
          artifact: { gatewayId, artifactId: tripArtifacts.duel },
          folderId: "games",
        },
      ],
    },
    ports,
    artifacts,
  )
}
