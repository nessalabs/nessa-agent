import { refusalCode, type ClientGroups } from "@nessa/client/internal"
import type { PublishedOutputs } from "../../application/ports"
import { parseQualifiedId } from "../../model/gateway-id"

export type OutputsCalls = {
  readonly artifacts: Pick<ClientGroups["artifacts"], "delete" | "unlinkSession">
}

export function outputsGateway({
  connected,
  newId,
}: {
  connected: (gatewayId: string) => Promise<OutputsCalls>
  newId: () => string
}): PublishedOutputs {
  return {
    async delete({ gatewayId, artifactId, sessionId }) {
      const { artifacts } = await connected(gatewayId)
      if (await found(artifacts.delete({ artifactId }, { requestId: newId() }))) return
      if (sessionId === undefined) return
      const conversationId = parseQualifiedId(sessionId).rawId
      await found(
        artifacts.unlinkSession(
          { artifactId, sessionId: conversationId },
          { requestId: newId() },
        ),
      )
    },
  }
}

async function found(change: Promise<unknown>): Promise<boolean> {
  try {
    await change
    return true
  } catch (error) {
    if (refusalCode(error) === "artifact_not_found") return false
    throw error
  }
}
