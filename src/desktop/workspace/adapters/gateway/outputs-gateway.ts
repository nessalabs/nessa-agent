import { NessaRpcError, type ArtifactsApi } from "@nessa/client/internal"
import type { PublishedOutputs } from "../../application/ports"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../model/gateway-id"

export interface OutputsClient {
  readonly artifacts: Pick<ArtifactsApi, "delete" | "unlink">
}

export class OutputsNotOffered extends Error {
  constructor() {
    super("This gateway cannot delete published files")
    this.name = "OutputsNotOffered"
  }
}

export function asOutputsClient(client: object): OutputsClient {
  const candidate = client as Partial<OutputsClient>
  if (typeof candidate.artifacts?.delete !== "function") throw new OutputsNotOffered()
  return candidate as OutputsClient
}

export function outputsGateway({
  local,
  remote,
  newId,
}: {
  local: () => Promise<OutputsClient>
  remote?: (gatewayId: string) => Promise<object>
  newId: () => string
}): PublishedOutputs {
  return {
    async delete({ gatewayId, artifactId, sessionId }) {
      const client =
        gatewayId === LOCAL_GATEWAY_ID
          ? await local()
          : remote
            ? asOutputsClient(await remote(gatewayId))
            : undefined
      if (!client) throw new OutputsNotOffered()
      const { artifacts } = client
      if (await found(artifacts.delete({ requestId: newId(), artifactId }))) return
      if (sessionId === undefined) return
      const conversationId = parseQualifiedId(sessionId).rawId
      await found(artifacts.unlink({ requestId: newId(), artifactId, conversationId }))
    },
  }
}

async function found(change: Promise<unknown>): Promise<boolean> {
  try {
    await change
    return true
  } catch (error) {
    if (error instanceof NessaRpcError && error.code === "artifact_not_found")
      return false
    throw error
  }
}
