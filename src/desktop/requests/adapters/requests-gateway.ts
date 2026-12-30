import {
  ApiRequestErrorCode,
  CallFailed,
  fromBase64,
  Refusal,
  refusalAmong,
  refusalCode,
  toBase64,
  type ClientGroups,
} from "@nessa/client/internal"
import { gatewayChannelRef } from "../../workspace/adapters/gateway/gateway-views"
import type { ChatIds } from "../../workspace/model/chat-place"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import type { Or, RequestsSource } from "../application/ports"
import { mostShownBytes } from "../model/answer"
import type { Answer, NotAnswered, SendRefusal, TextRefusal } from "../model/request"
import type { Ready } from "../model/to-send"

export type RequestsClient = Pick<ClientGroups, "apiRequests" | "window">

const requestRefusal = refusalAmong(ApiRequestErrorCode)

const words: Readonly<Record<ApiRequestErrorCode, TextRefusal>> = {
  session_not_found: "unavailable",
  session_works_elsewhere: "unavailable",
  api_request_gone: "gone",
  api_request_too_large: "too_large",
  api_requests_not_answered: "unanswered",
  api_requests_busy: "busy",
}

function notRead(cause: unknown): TextRefusal {
  const code = requestRefusal(cause)
  if (code !== undefined) return words[code]
  return refusalCode(cause) === "not_allowed" ? "not_allowed" : "unanswered"
}

function notFound(cause: unknown) {
  const why = notRead(cause)
  return why === "gone" || why === "too_large" ? "unanswered" : why
}

const sendWords: ReadonlyMap<string | undefined, SendRefusal> = new Map([
  ["local_page_unreachable", "nothing_there"],
  ["local_page_timeout", "too_late"],
  ["local_page_port_refused", "nessas_own_port"],
  ["project_not_found", "not_allowed"],
  ["not_allowed", "not_allowed"],
  ["busy", "busy"],
])

const notAnswered = (cause: unknown): NotAnswered => ({
  why: sendWords.get(refusalCode(cause)) ?? "unanswered",
  mayHaveArrived:
    cause instanceof Refusal || cause instanceof CallFailed
      ? cause.applied !== "no"
      : true,
})

async function bodyOf(
  window: RequestsClient["window"],
  first: Uint8Array,
  size: number,
  answerId: string | undefined,
): Promise<Uint8Array> {
  const parts = [first]
  let read = first.length
  while (answerId !== undefined && read < size) {
    const next = await window
      .readLocalPage({ answerId, offset: read })
      .catch(() => undefined)
    const part = next ? fromBase64(next.body) : new Uint8Array()
    if (part.length === 0) break
    if (read < mostShownBytes) parts.push(part)
    read += part.length
  }
  const kept = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0))
  let at = 0
  for (const part of parts) {
    kept.set(part, at)
    at += part.length
  }
  return kept.slice(0, mostShownBytes)
}

export function gatewayRequests(
  connected: (gatewayId: string) => Promise<RequestsClient>,
  { runsOn }: Pick<ChatIds, "runsOn">,
  now: () => number,
): RequestsSource {
  const asks = async <Value, Why>(
    chat: string,
    call: (client: RequestsClient, sessionId: string) => Promise<Value>,
    whyOf: (cause: unknown) => Why,
  ): Promise<Or<Value, Why>> => {
    try {
      const { gatewayId, rawId } = runsOn(chat)
      return { ok: true, value: await call(await connected(gatewayId), rawId) }
    } catch (cause) {
      return { ok: false, why: whyOf(cause) }
    }
  }

  const sends = async (
    { window }: RequestsClient,
    project: string,
    { method, port, path, headers, body }: Ready,
  ): Promise<Answer> => {
    const started = now()
    const first = await window.requestLocalPage({
      projectId: gatewayChannelRef(parseQualifiedId(project).rawId),
      method,
      port,
      path,
      headers: headers.map((header) => ({ ...header })),
      ...(body.length > 0 ? { body: toBase64(body) } : {}),
    })
    const milliseconds = now() - started
    const { status, size, truncated, answerId, leftOut } = first
    return {
      status,
      headers: first.headers,
      body: await bodyOf(window, fromBase64(first.body), size, answerId),
      size,
      isCut: truncated,
      milliseconds,
      leftOut,
    }
  }

  return {
    find: (chat) =>
      asks(
        chat,
        async ({ apiRequests }, sessionId) => {
          const { items, hasMore } = await apiRequests.list({ sessionId })
          return { requests: items, hasMore }
        },
        notFound,
      ),
    read: (chat, id) =>
      asks(
        chat,
        async ({ apiRequests }, sessionId) => {
          const { mark, ...text } = await apiRequests.get({ sessionId, id })
          return { text, mark }
        },
        notRead,
      ),
    send: async (chat, project, request) => {
      const client = await connected(runsOn(chat).gatewayId).catch(() => undefined)
      if (client === undefined)
        return { ok: false, why: { why: "unanswered", mayHaveArrived: false } }
      try {
        return { ok: true, value: await sends(client, project, request) }
      } catch (cause) {
        return { ok: false, why: notAnswered(cause) }
      }
    },
  }
}
