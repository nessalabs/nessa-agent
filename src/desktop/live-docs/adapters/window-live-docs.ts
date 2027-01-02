import type { LiveDocs } from "../application/ports"
import type { BinarySocket } from "./gateway/binary-ws-client"
import { binaryWsDocsConnection, type BinaryWsEndpoint } from "./gateway/binary-ws-docs"
import type { DocsConnection } from "./gateway/doc-link"
import { docsConnection, saveDocVersion, type DocClient } from "./gateway/gateway-docs"
import { gatewayLiveDocs, type LiveDocsOptions } from "./gateway/live-docs"
import { windowKeeping, windowOutboxes } from "./window-storage"

export const BINARY_WS_STORAGE_KEY = "nessa.liveDocs.binaryWs"

export function isBinaryWsEnabled(
  page?: Partial<Pick<Window, "localStorage" | "location">>,
): boolean {
  let stored: boolean
  try {
    stored = page?.localStorage?.getItem(BINARY_WS_STORAGE_KEY) === "1"
  } catch {
    stored = false
  }
  if (stored) return true
  const search = page?.location?.search
  if (!search) return false
  return new URLSearchParams(search).get("binaryWs") === "1"
}

export function binaryWsUrlOf(rawUrl: string | undefined): string | undefined {
  if (!rawUrl) return undefined
  try {
    const parsed = new URL(rawUrl)
    if (
      parsed.protocol !== "http:" &&
      parsed.protocol !== "https:" &&
      parsed.protocol !== "ws:" &&
      parsed.protocol !== "wss:"
    )
      return undefined
    const protocol =
      parsed.protocol === "https:" || parsed.protocol === "wss:" ? "wss:" : "ws:"
    return `${protocol}//${parsed.host}/ws/live-docs`
  } catch {
    return undefined
  }
}

export function docsConnectionFor({
  control,
  endpoint,
  createSocket,
}: {
  readonly control: DocClient
  readonly endpoint: BinaryWsEndpoint | undefined
  readonly createSocket?: (url: string) => BinarySocket
}): DocsConnection {
  if (endpoint) {
    return binaryWsDocsConnection({
      control,
      url: endpoint.url,
      ...(endpoint.ticket !== undefined ? { ticket: endpoint.ticket } : {}),
      ...(createSocket ? { createSocket } : {}),
      saveVersion: (liveId) => saveDocVersion(control.cloud, liveId),
    })
  }
  return docsConnection(control)
}

export function windowLiveDocs({
  client,
  binaryWs,
  createSocket,
  ...options
}: Omit<LiveDocsOptions, "client" | "keeping" | "merge" | "words" | "outboxes"> & {
  readonly client: (gatewayId: string) => Promise<DocClient>
  readonly binaryWs?: (gatewayId: string) => Promise<BinaryWsEndpoint | undefined>
  readonly createSocket?: (url: string) => BinarySocket
}): LiveDocs {
  return gatewayLiveDocs({
    ...options,
    client: async (gatewayId) => {
      const control = await client(gatewayId)
      const endpoint = await binaryWs?.(gatewayId)
      return docsConnectionFor({
        control,
        endpoint,
        ...(createSocket ? { createSocket } : {}),
      })
    },
    ...(typeof indexedDB === "undefined"
      ? {}
      : { keeping: windowKeeping(options.after) }),
    merge: async (updates) => (await import("yjs")).mergeUpdates(updates),
    words: async (updates) => (await import("./yjs/typed-words")).typedWords(updates),
    outboxes: windowOutboxes(options.after),
  })
}
