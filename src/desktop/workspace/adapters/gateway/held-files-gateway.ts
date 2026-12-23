import {
  refusalCode,
  type ClientFiles,
  type ConversationErrorCode,
} from "@nessa/client/internal"
import {
  heldFileReader,
  HeldFileReadError,
  type HeldFileReader,
} from "../../../../conversation"
import { artifactHeldBy } from "../../model/artifacts"
import { parseQualifiedId } from "../../model/gateway-id"
import { withOrWithoutChat } from "./without-chat"

const notThroughThisChat: readonly ConversationErrorCode[] = [
  "attachment_not_found",
  "conversation_deleted",
  "conversation_not_found",
]

export function heldFilesGateway(
  files: (gatewayId: string) => Promise<Pick<ClientFiles, "read">>,
): HeldFileReader {
  return (holder, file, signal) => {
    const key = artifactHeldBy(holder)
    if (!key) {
      const { gatewayId, rawId } = parseQualifiedId(holder)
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
