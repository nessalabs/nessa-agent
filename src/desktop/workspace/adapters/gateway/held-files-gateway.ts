import { NessaHeldFileError, type AttachmentApi } from "@nessa/client/internal"
import {
  heldFileReader,
  HeldFileReadError,
  type HeldFileReader,
} from "../../../../conversation"
import { artifactHeldBy } from "../../model/artifacts"
import { parseQualifiedId } from "../../model/gateway-id"
import { withOrWithoutChat } from "./without-chat"

const notThroughThisChat: readonly NessaHeldFileError["code"][] = [
  "not_held",
  "conversation_deleted",
  "conversation_not_found",
]

export function heldFilesGateway(
  attachments: (gatewayId: string) => Promise<AttachmentApi>,
): HeldFileReader {
  return (holder, file, signal) => {
    const key = artifactHeldBy(holder)
    if (!key) {
      const { gatewayId, rawId } = parseQualifiedId(holder)
      return heldFileReader(() => attachments(gatewayId))(rawId, file, signal)
    }
    const through = (held: string | { readonly artifactId: string }) =>
      heldFileReader(() => attachments(key.gatewayId))(held, file, signal)
    return withOrWithoutChat(
      key,
      through,
      () => through({ artifactId: key.artifactId }),
      (error) =>
        error instanceof HeldFileReadError &&
        error.cause instanceof NessaHeldFileError &&
        notThroughThisChat.includes(error.cause.code),
    )
  }
}
