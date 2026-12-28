import { refusalCode, type ConnectionState } from "@nessa/client/internal"

export interface WatchedClient {
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

const refusedForGood: ReadonlySet<string> = new Set([
  "invalid_request",
  "not_allowed",
  "not_supported",
])

export interface LatestSender<Value> {
  put(value: Value): void
  isLatest(value: Value): boolean
  resting(): boolean
}

export function latestSender<Client extends WatchedClient, Value>(options: {
  connected: () => Promise<Client>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  starting?: () => void
  send: (client: Client, value: Value) => Promise<void>
  refused: (value: Value, error: unknown) => void
  rested?: () => void
}): LatestSender<Value> {
  let latest: { readonly value: Value } | undefined
  let sending = false
  let owed = false
  let watched: Client | undefined
  let unwatch: (() => void) | undefined
  let cancelRetry: (() => void) | undefined

  const retry = () => {
    if (cancelRetry) return
    cancelRetry = options.after(options.retryMs, () => {
      cancelRetry = undefined
      void flush()
    })
  }
  const watch = (client: Client) => {
    if (watched === client) return
    unwatch?.()
    watched = client
    unwatch = client.onConnectionStateChange((state) => {
      if (state.status === "connected") void flush()
      else if (state.status === "closed") retry()
    })
  }
  const flush = async (): Promise<void> => {
    if (latest === undefined) return
    if (sending) {
      owed = true
      return
    }
    cancelRetry?.()
    cancelRetry = undefined
    sending = true
    try {
      do {
        owed = false
        options.starting?.()
        const client = await options.connected()
        watch(client)
        const { value } = latest
        try {
          await options.send(client, value)
        } catch (error) {
          const code = refusalCode(error)
          if (code === undefined || !refusedForGood.has(code)) throw error
          options.refused(value, error)
        }
      } while (owed)
    } catch {
      retry()
    } finally {
      sending = false
    }
    if (owed) void flush()
    else options.rested?.()
  }
  return {
    put(value) {
      latest = { value }
      void flush()
    },
    isLatest: (value) => latest !== undefined && latest.value === value,
    resting: () => !sending && !owed,
  }
}
