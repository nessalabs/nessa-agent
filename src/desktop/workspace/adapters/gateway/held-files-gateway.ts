import {
  refusalCode,
  type ClientFiles,
  type SessionErrorCode,
} from "@nessa/client/internal"
import {
  heldFileReader,
  HeldFileReadError,
  type HeldFileReader,
} from "../../../../conversation"
import { artifactHeldBy } from "../../model/artifacts"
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
