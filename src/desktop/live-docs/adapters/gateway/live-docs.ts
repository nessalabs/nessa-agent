import type { Outboxes } from "@nessalabs/nessa-sync-web"
import type { LiveDocs, Lost } from "../../application/ports"
import { typingLock } from "../crypto/typing-lock"
import { createCourier } from "./courier"
import { gatewayDocLink, type DocClient, type DocLink } from "./doc-link"
import { gatewayDocSession, sendWhatIsLeft } from "./doc-session"

export interface LastingNames {
  lasting(gatewayId: string): string
  current(name: string): string | undefined
}

export function gatewayLiveDocs({
  client,
  gateways,
  after,
  retryMs,
  merge,
  words,
  outboxes,
  notSaved,
}: {
  client: (gatewayId: string) => Promise<DocClient>
  gateways: LastingNames
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  merge: (updates: Uint8Array[]) => Promise<Uint8Array>
  words: (updates: Uint8Array[]) => Promise<string>
  outboxes: Outboxes
  notSaved: (lost: Lost) => Promise<void>
}): LiveDocs {
  const links = new Map<string, DocLink>()
  const linkOf = (name: string) => {
    const held = links.get(name)
    if (held) return held
    const made = gatewayDocLink({
      connected: async () => {
        const gatewayId = gateways.current(name)
        if (gatewayId === undefined) throw new Error("This gateway is not set up here")
        return client(gatewayId)
      },
      isRemoved: () => gateways.current(name) === undefined,
      after,
      retryMs,
    })
    links.set(name, made)
    return made
  }
  const partsOf = (name: string, artifactId: string) => ({
    artifactId,
    link: linkOf(name),
    outbox: () => outboxes.open({ scope: name, stream: artifactId }),
    lockOf: typingLock,
    after,
    merge,
    words,
  })
  const courier = createCourier({
    left: () => outboxes.left(),
    knows: (name) => gateways.current(name) !== undefined,
    send: ({ scope, stream }) => sendWhatIsLeft({ ...partsOf(scope, stream), notSaved }),
    after,
  })
  courier.look()
  return {
    session: (key, host) => {
      const session = gatewayDocSession({
        ...partsOf(gateways.lasting(key.gatewayId), key.artifactId),
        notSaved: (lost) => host.notSaved(lost),
        notLive: () => host.notLive(),
      })
      return {
        open: (listener) => {
          courier.look()
          return session.open(listener)
        },
      }
    },
  }
}
