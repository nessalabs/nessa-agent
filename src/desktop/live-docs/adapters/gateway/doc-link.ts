import type { ConnectionState } from "@nessa/client/internal"
import type { DocClient, GatewayDocs } from "./gateway-docs"

export interface DocsConnection extends Pick<
  DocClient,
  "connectionState" | "onConnectionStateChange"
> {
  readonly docs: GatewayDocs
}

export interface DocLink {
  follow(
    listener: (docs: GatewayDocs | undefined) => void,
    removed?: () => void,
  ): () => void
}

export function gatewayDocLink({
  connected,
  isRemoved = () => false,
  after,
  retryMs,
}: {
  connected: () => Promise<DocsConnection>
  isRemoved?: () => boolean
  after: (ms: number, run: () => void) => () => void
  retryMs: number
}): DocLink {
  return {
    follow(listener, removed) {
      let stopped = false
      let release: (() => void) | undefined
      const retry = () => {
        release = after(retryMs, attach)
      }
      const attach = () => {
        connected().then(
          (client) => {
            if (stopped) return
            const show = ({ status }: ConnectionState) => {
              if (status === "closed") {
                release?.()
                retry()
              }
              listener(status === "connected" ? client.docs : undefined)
            }
            release = client.onConnectionStateChange(show)
            show(client.connectionState)
          },
          () => {
            if (stopped) return
            retry()
            if (isRemoved()) removed?.()
          },
        )
      }
      attach()
      return () => {
        stopped = true
        release?.()
      }
    },
  }
}
