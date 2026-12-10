import {
  ConversationErrorCode,
  NessaConversationMutationError,
  type ConversationApi,
} from "@nessa/client"
import type { PublishedOutputs } from "../../application/ports"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../model/gateway-id"

export interface OutputsClient {
  readonly conversation: Pick<ConversationApi, "unpublish">
}

export class OutputsNotOffered extends Error {
  constructor() {
    super("This gateway cannot delete published files")
    this.name = "OutputsNotOffered"
  }
}

export function asOutputsClient(client: object): OutputsClient {
  const candidate = client as Partial<OutputsClient>
  if (typeof candidate.conversation?.unpublish !== "function")
    throw new OutputsNotOffered()
  return candidate as OutputsClient
}

export function outputsGateway({
  local,
  remote,
}: {
  local: () => Promise<OutputsClient>
  remote?: (gatewayId: string) => Promise<object>
}): PublishedOutputs {
  return {
    async unpublish(sessionId, artifactId) {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      const client =
        gatewayId === LOCAL_GATEWAY_ID
          ? await local()
          : remote
            ? asOutputsClient(await remote(gatewayId))
            : undefined
      if (!client) throw new OutputsNotOffered()
      try {
        await client.conversation.unpublish(rawId, artifactId)
      } catch (error) {
        if (
          error instanceof NessaConversationMutationError &&
          error.code === ConversationErrorCode.ArtifactNotFound
        )
          return
        throw error
      }
    },
  }
}
