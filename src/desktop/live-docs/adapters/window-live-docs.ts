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

export function binaryWsEndpointsOf(
  rawUrl: string | undefined,
): { readonly wsUrl: string; readonly ticketUrl: string } | undefined {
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
    const secure = parsed.protocol === "https:" || parsed.protocol === "wss:"
    const search = parsed.search
    return {
      wsUrl: `${secure ? "wss:" : "ws:"}//${parsed.host}/ws/live-docs${search}`,
      ticketUrl: `${secure ? "https:" : "http:"}//${parsed.host}/ws/live-docs/ticket${search}`,
    }
  } catch {
    return undefined
  }
}

export function binaryWsUrlOf(rawUrl: string | undefined): string | undefined {
  return binaryWsEndpointsOf(rawUrl)?.wsUrl
}

const DEFAULT_TICKET_TIMEOUT_MS = 5_000

export async function resolveBinaryWsToken({
  isLocal,
  gatewayId,
  sessionUrl,
  wsUrl,
  bridged,
  registryToken,
}: {
  readonly isLocal: boolean
  readonly gatewayId: string
  readonly sessionUrl?: string | undefined
  readonly wsUrl?: string | undefined
  readonly bridged?: {
    readonly credentialSource: {
      load(context: { clientId: string; stage: string; url: string }): Promise<string>
    }
    readonly stage: string
  }
  readonly registryToken?: (gatewayId: string) => string | undefined
}): Promise<string | undefined> {
  if (!isLocal) return registryToken?.(gatewayId)
  const targetUrl = sessionUrl ?? wsUrl
  if (!bridged || !targetUrl) return undefined
  try {
    const token = await bridged.credentialSource.load({
      clientId: "nessa-panel",
      stage: bridged.stage,
      url: targetUrl,
    })
    return token.length > 0 ? token : undefined
  } catch {
    return undefined
  }
}

export async function mintBinaryWsEndpoint({
  rawUrl,
  bearerToken,
  fetchFn = globalThis.fetch,
  timeoutMs = DEFAULT_TICKET_TIMEOUT_MS,
  after,
}: {
  readonly rawUrl: string | undefined
  readonly bearerToken?: string | undefined
  readonly fetchFn?: typeof fetch
  readonly timeoutMs?: number
  readonly after?: (ms: number, run: () => void) => () => void
}): Promise<BinaryWsEndpoint | undefined> {
  const urls = binaryWsEndpointsOf(rawUrl)
  if (!urls || typeof fetchFn !== "function") return undefined
  const controller = new AbortController()
  const cancelTimer = after
    ? after(timeoutMs, () => controller.abort())
    : (() => {
        const timer = globalThis.setTimeout(() => controller.abort(), timeoutMs)
        return () => globalThis.clearTimeout(timer)
      })()
  try {
    const response = await fetchFn(urls.ticketUrl, {
      method: "POST",
      credentials: "include",
      signal: controller.signal,
      ...(bearerToken ? { headers: { Authorization: `Bearer ${bearerToken}` } } : {}),
    })
    if (!response.ok) return undefined
    const body = (await response.json()) as { readonly ticket?: unknown } | null
    if (!body || typeof body.ticket !== "string" || body.ticket.length === 0)
      return undefined
    return { url: urls.wsUrl, ticket: body.ticket }
  } catch {
    return undefined
  } finally {
    cancelTimer()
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
