import type { ConnectionState, DocsApi } from "@nessa/client/internal"

export interface DocClient {
  readonly docs: DocsApi
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

export interface DocLink {
  follow(listener: (docs: DocsApi | undefined) => void, removed?: () => void): () => void
}

export function gatewayDocLink({
  connected,
  isRemoved = () => false,
  after,
  retryMs,
}: {
  connected: () => Promise<DocClient>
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
