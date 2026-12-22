import type { LiveDocs } from "../../application/ports"
import { gatewayDocLink, type DocClient, type DocLink } from "./doc-link"
import { gatewayDocSession } from "./doc-session"

export function gatewayLiveDocs({
  client,
  after,
  retryMs,
  merge,
}: {
  client: (gatewayId: string) => Promise<DocClient>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  merge: (updates: Uint8Array[]) => Promise<Uint8Array>
}): LiveDocs {
  const links = new Map<string, DocLink>()
  const linkOf = (gatewayId: string) => {
    const held = links.get(gatewayId)
    if (held) return held
    const made = gatewayDocLink({ connected: () => client(gatewayId), after, retryMs })
    links.set(gatewayId, made)
    return made
  }
  return {
    session: ({ gatewayId, artifactId }, { notSaved, notLive }) =>
      gatewayDocSession({
        artifactId,
        link: linkOf(gatewayId),
        after,
        merge,
        notSaved,
        notLive,
      }),
  }
}
