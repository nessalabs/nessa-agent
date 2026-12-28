import { randomBytes, randomUUID } from "node:crypto"
import { WebSocketServer, type WebSocket } from "ws"
import { json, listens, objectOf, type Asked } from "./http.ts"

export const VOICE_KEY = "sk-local"

type Event = Record<string, unknown> & { readonly type: string }

export type ToolCall = { readonly name: string; readonly arguments: object }

type Session = { readonly endsAtMs: number; readonly tools: readonly string[] }

function sessionIn(body: string, nowMs: number): Session {
  const { expires_after, session } = objectOf(body) as {
    readonly expires_after?: { readonly seconds?: number }
    readonly session?: { readonly tools?: readonly { readonly name: string }[] }
  }
  return {
    endsAtMs: nowMs + (expires_after?.seconds ?? 0) * 1000,
    tools: (session?.tools ?? []).map(({ name }) => name),
  }
}

export async function pretendVoice(port: number, nowMs: () => number) {
  const secrets = new Map<string, Session>()
  const calls = new Map<WebSocket, readonly string[]>()
  const heard: string[] = []

  const answers = ({ method, url, headers, body }: Asked) => {
    if (method !== "POST" || url.pathname !== "/v1/realtime/client_secrets")
      return json(404, {})
    if (headers.authorization !== `Bearer ${VOICE_KEY}`)
      return json(401, { error: { message: `The key here is ${VOICE_KEY}` } })
    const value = `ek_${randomBytes(12).toString("hex")}`
    const session = sessionIn(body, nowMs())
    secrets.set(value, session)
    return json(200, { value, expires_at: Math.floor(session.endsAtMs / 1000) })
  }

  const speaks = (call: WebSocket, said: string, output: readonly object[] = []) => {
    const events: Event[] = [
      { type: "response.created" },
      ...said
        .split(/(?<= )/)
        .map((delta) => ({ type: "response.output_audio_transcript.delta", delta })),
      { type: "response.done", response: { status: "completed", output } },
    ]
    for (const event of events) call.send(JSON.stringify(event))
  }

  const answersApp = (call: WebSocket, last: string[], event: Event) => {
    if (event.type === "conversation.item.create") {
      const item = event.item as {
        readonly type?: string
        readonly output?: string
        readonly content?: readonly { readonly text?: string }[]
      }
      last.push(
        item.type === "function_call_output"
          ? `The app answered: ${item.output}`
          : (item.content ?? []).map(({ text = "" }) => text).join(" "),
      )
    }
    if (event.type === "response.create")
      speaks(call, last.splice(0).at(-1)?.slice(0, 300) || "I am here.")
  }

  const connected = (call: WebSocket, tools: readonly string[]) => {
    const last: string[] = []
    calls.set(call, tools)
    call.on("close", () => calls.delete(call))
    call.on("error", () => calls.delete(call))
    call.on("message", (raw) => {
      try {
        answersApp(call, last, JSON.parse(String(raw)) as Event)
      } catch {
        call.close(1003)
      }
    })
    call.send(JSON.stringify({ type: "session.created" }))
  }

  const server = await listens(port, answers, (http) => {
    const sockets = new WebSocketServer({ noServer: true })
    http.on("upgrade", (request, socket, head) => {
      const secret = new URL(request.url ?? "/", "http://outside").searchParams.get(
        "secret",
      )
      const session = secrets.get(secret ?? "")
      secrets.delete(secret ?? "")
      if (session === undefined || session.endsAtMs <= nowMs()) {
        socket.end("HTTP/1.1 401 Unauthorized\r\nconnection: close\r\n\r\n")
        return
      }
      sockets.handleUpgrade(request, socket, head, (call) =>
        connected(call, session.tools),
      )
    })
  })

  return {
    calls: () => calls.size,
    heard: () => heard,
    says(words: string, wanted?: ToolCall): number {
      heard.push(words)
      for (const [call, offered] of calls) {
        const item_id = `item_${randomUUID()}`
        for (const event of [
          { type: "input_audio_buffer.speech_started", item_id },
          { type: "input_audio_buffer.committed", item_id },
          {
            type: "conversation.item.input_audio_transcription.completed",
            item_id,
            transcript: words,
          },
        ])
          call.send(JSON.stringify(event))
        const usual = /^(stop|cancel)\b/i.test(words) ? "stop_agent" : "send_to_agent"
        const tool = wanted ?? { name: usual, arguments: {} }
        const asks = offered.includes(tool.name)
          ? [
              {
                type: "function_call",
                name: tool.name,
                call_id: `call_${randomUUID()}`,
                arguments: JSON.stringify(tool.arguments),
              },
            ]
          : []
        speaks(call, asks.length > 0 ? "On it." : "I heard you.", asks)
      }
      return calls.size
    },
    close() {
      for (const call of calls.keys()) call.terminate()
      server.closeAllConnections()
      server.close()
    },
  }
}
