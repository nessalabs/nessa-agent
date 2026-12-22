import type { ConnectionState, DocsApi } from "@nessa/client"

export interface DocClient {
  readonly docs: DocsApi
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

/** The gateway's live documents while the window is connected to it, else undefined. */
export interface DocLink {
  follow(listener: (docs: DocsApi | undefined) => void): () => void
}

export function gatewayDocLink({
  connected,
  after,
  retryMs,
}: {
  connected: () => Promise<DocClient>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
}): DocLink {
  return {
    follow(listener) {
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
            if (!stopped) retry()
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
