import { whenUsed } from "../../../cloud/adapters/gateway/when-used"
import type { FolderSource } from "../../application/ports"

export function foldersWhenUsed(load: () => Promise<FolderSource>): FolderSource {
  const { part, follow } = whenUsed(load)
  return {
    folders: async () => (await part()).folders(),
    move: async (requestId, move) => (await part()).move(requestId, move),
    make: async (requestId, artifact) => (await part()).make(requestId, artifact),
    change: async (requestId, change) => (await part()).change(requestId, change),
    follow,
  }
}
