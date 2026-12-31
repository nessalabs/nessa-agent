import {
  refusalCode,
  type ClientFiles,
  type SessionErrorCode,
} from "@nessa/client/internal"
import {
  heldFileReader,
  HeldFileReadError,
  type HeldFileReader,
  type PageReader,
} from "../../../../conversation"
import { artifactHeldBy, artifactHolder } from "../../model/artifacts"
import type { ChatIds } from "../../model/chat-place"
import { withOrWithoutChat } from "./without-chat"

const notThroughThisChat: readonly SessionErrorCode[] = [
  "attachment_not_found",
  "session_deleted",
  "session_not_found",
]

export function heldFilesGateway(
  files: (gatewayId: string) => Promise<Pick<ClientFiles, "read">>,
  { runsOn }: Pick<ChatIds, "runsOn">,
): HeldFileReader {
  return (holder, file, signal) => {
    const key = artifactHeldBy(holder)
    if (!key) {
      const { gatewayId, rawId } = runsOn(holder)
      return heldFileReader(() => files(gatewayId))(rawId, file, signal)
    }
    const through = (held: string | { readonly artifactId: string }) =>
      heldFileReader(() => files(key.gatewayId))(held, file, signal)
    return withOrWithoutChat(
      key,
      through,
      () => through({ artifactId: key.artifactId }),
      (error) =>
        error instanceof HeldFileReadError &&
        notThroughThisChat.some((code) => code === refusalCode(error)),
    )
  }
}

export function pageReader(
  read: HeldFileReader,
  { runsOn }: Pick<ChatIds, "runsOn">,
): PageReader {
  return async ({ sessionId, artifactId }, file, signal) => {
    if (sessionId === undefined) throw new Error("a page here is read through its chat")
    const { gatewayId } = runsOn(sessionId)
    return read(artifactHolder({ gatewayId, artifactId, sessionId }), file, signal)
  }
}
