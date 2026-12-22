import type { ArtifactKey } from "../../model/artifacts"
import { parseQualifiedId } from "../../model/gateway-id"

export async function withOrWithoutChat<T>(
  key: ArtifactKey,
  inChat: (conversationId: string) => Promise<T>,
  alone: () => Promise<T>,
  notFound: (error: unknown) => boolean,
): Promise<T> {
  if (key.sessionId === undefined) return alone()
  try {
    return await inChat(parseQualifiedId(key.sessionId).rawId)
  } catch (error) {
    if (!notFound(error)) throw error
    return alone().catch(() => {
      throw error
    })
  }
}
