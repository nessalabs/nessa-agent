import type { Page } from "playwright"
import type { VoiceCall } from "@nessa/client/internal"
import { waitFor } from "../../src/index.ts"
import { chatRow } from "./rows.ts"
import {
  openScriptedGatewayPage,
  type RpcResponse,
  type ScriptedGatewayHandler,
} from "./scripted-gateway.ts"
import { tellView } from "./view-follow.ts"

export const VOICE_CHAT_ID = "33333333-4444-4555-8666-777777777771"

type Base = Parameters<typeof openScriptedGatewayPage>[0]
type Realtime = Record<string, unknown> & { readonly type?: string }

export async function openVoiceChatPage(
  base: Base,
  {
    now,
    keySaved: alreadySaved,
    prepare,
    handle,
  }: {
    readonly now: () => number
    readonly keySaved: boolean
    readonly prepare?: (page: Page) => Promise<void>
    readonly handle?: ScriptedGatewayHandler
  },
) {
  let keySaved = alreadySaved
  const calls: Record<string, unknown>[] = []
  const heard: Realtime[] = []
  let speak: ((event: Realtime) => void) | null = null
  let open = 0
  const conversation = {
    sessionId: VOICE_CHAT_ID,
    title: "Voice eval chat",
    preview: "Voice eval preview",
    createdAtMs: 1_000,
    updatedAtMs: 2_000,
    running: false,
    archived: false,
  }

  const view = {
    sessionId: VOICE_CHAT_ID,
    revision: "1",
    serverNowMs: now(),
    messages: [],
    pending: [],
    tools: [],
    artifacts: [],
    artifactsTotal: 0,
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    permissions: [],
    questions: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: true,
      permissions: true,
      imageInput: false,
      agentFeatures: {
        permissionDenial: "supported_for_offered_permission_reviews",
        nativeHookSuppression: "unknown",
        nativeHooks: "off",
        compactionReporting: "unsupported_not_implemented",
        modelSwitchReporting: "unsupported_not_implemented",
        permissionDeferral: "unsupported_not_implemented",
        elicitationForwarding: "unknown",
        preToolPolicy: "unknown",
        policyEndTurn: "unknown",
        policyCloseAgentSession: "unknown",
        incomingElicitation: "unknown",
      },
    },
    lifecycle: { phase: "attached" },
    truncated: false,
    earlier: false,
    queueComplete: true,
    transcriptState: "complete",
    title: "Voice eval chat",
    approvalMode: "ask",
    approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
    agent: "claude",
    model: "claude-sonnet-5",
  }

  const answer = (
    method: string,
    params: Record<string, unknown>,
  ): RpcResponse | null => {
    switch (method) {
      case "voice.getStatus":
        return { ok: true, payload: { keySaved, model: "gpt-realtime" } }
      case "voice.setKey":
        keySaved = true
        return { ok: true, payload: { keySaved, model: "gpt-realtime" } }
      case "voice.deleteKey":
        keySaved = false
        return { ok: true, payload: { keySaved, model: "gpt-realtime" } }
      case "voice.startCall": {
        if (!keySaved)
          return {
            ok: false,
            error: { code: "voice_key_missing", message: "No voice key saved." },
          }
        calls.push(params)
        const origin = new URL(base.url()).origin.replace(/^http/, "ws")
        const call: VoiceCall = {
          transport: "scripted",
          callUrl: `${origin}/voice-scripted`,
          clientSecret: `eval-secret-${calls.length}`,
          expiresAtMs: now() + 60_000,
          model: "gpt-realtime",
        }
        return { ok: true, payload: call }
      }
      default:
        return null
    }
  }

  const scripted = await openScriptedGatewayPage(base, {
    now,
    desktopHost: true,
    conversations: [conversation],
    methods: [
      "gateway.getHealth",
      "connection.get",
      "window.publish",
      "sessions.followList",
      "follows.stop",
      "sessions.get",
      "sessions.followView",
      "projects.list",
      "mcpServers.list",
      "terminals.list",
      "agents.listDetails",
      "agents.list",
      "voice.getStatus",
      "voice.setKey",
      "voice.deleteKey",
      "voice.startCall",
      "shares.listReceived",
      "shares.getCandidates",
      "organization.getLink",
      "budgets.list",
      "credentials.list",
    ],
    beforeGoto: async (page) => {
      await prepare?.(page)
      await page.routeWebSocket(/\/voice-scripted/, (ws) => {
        open += 1
        speak = (event) => ws.send(JSON.stringify(event))
        ws.onMessage((raw) => {
          try {
            heard.push(JSON.parse(String(raw)) as Realtime)
          } catch {
            return
          }
        })
        ws.onClose(() => {
          open -= 1
        })
        ws.send(JSON.stringify({ type: "session.created" }))
      })
    },
    handle: (method, params, socket, emitEvent) => {
      const own = handle?.(method, params, socket, emitEvent)
      if (own) return own
      if (method === "sessions.get") return { ok: true, payload: view }
      if (method === "sessions.followView") {
        queueMicrotask(() => tellView(emitEvent, params.followId, view))
        return { ok: true, payload: {} }
      }
      return answer(method, params) ?? undefined
    },
  })

  let said = 0
  return {
    ...scripted,
    calls,
    heard,
    openCalls: () => open,
    outputs: () =>
      heard.flatMap(({ item }) => {
        const { type, output } = (item ?? {}) as { type?: string; output?: string }
        return type === "function_call_output" ? [output] : []
      }),
    says(words: string, tool: { readonly name: string; readonly given?: object }) {
      const item_id = `item_${++said}`
      const tell = speak
      if (!tell) throw new Error("no call is open")
      tell({ type: "input_audio_buffer.committed", item_id })
      tell({
        type: "conversation.item.input_audio_transcription.completed",
        item_id,
        transcript: words,
      })
      tell({ type: "response.created" })
      tell({
        type: "response.done",
        response: {
          status: "completed",
          output: [
            {
              type: "function_call",
              name: tool.name,
              call_id: `call_${said}`,
              arguments: JSON.stringify(tool.given ?? {}),
            },
          ],
        },
      })
    },
    async openChat(abort: AbortSignal) {
      const row = chatRow(scripted.page, VOICE_CHAT_ID).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "voice chat row to appear in sidebar",
      )
      await row.click()
    },
  }
}
