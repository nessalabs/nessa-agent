import {
  LinkedFolderError,
  type LinkedFolderFailure,
  type LinkedFolders,
} from "../../application/ports"
import type { WorkspaceCommand } from "./commands"

export function linkedFolderFailure(error: unknown): LinkedFolderFailure {
  return error instanceof LinkedFolderError ? error.failure : "unavailable"
}

function held(folders: LinkedFolders | undefined): LinkedFolders {
  if (!folders) throw new LinkedFolderError("unavailable")
  return folders
}

export function readLinkedFolders(
  channelId: string,
): WorkspaceCommand<Promise<readonly string[]>> {
  return async (_dispatch, _getState, { linkedFolders }) =>
    held(linkedFolders).list(channelId)
}

export function linkFolder(channelId: string): WorkspaceCommand<Promise<boolean>> {
  return async (_dispatch, _getState, { linkedFolders, paths }) => {
    const folder = (await paths?.folder()) ?? null
    if (folder === null) return false
    await held(linkedFolders).link(channelId, folder)
    return true
  }
}

export function unlinkFolder({
  channelId,
  path,
}: {
  channelId: string
  path: string
}): WorkspaceCommand<Promise<void>> {
  return async (_dispatch, _getState, { linkedFolders }) =>
    held(linkedFolders).unlink(channelId, path)
}

export function answerFolderAsk({
  askId,
  allow,
}: {
  askId: string
  allow: boolean
}): WorkspaceCommand<Promise<LinkedFolderFailure | null>> {
  return async (_dispatch, _getState, { linkedFolders, chatPlaces }) => {
    let failure: LinkedFolderFailure | null = null
    try {
      await held(linkedFolders).answer(askId, allow)
    } catch (error) {
      failure = linkedFolderFailure(error)
      if (failure !== "gone") console.error("Answering for a folder failed", error)
    }
    await chatPlaces?.read().catch((error: unknown) => {
      console.error("Reading where chats run failed", error)
    })
    return failure
  }
}
