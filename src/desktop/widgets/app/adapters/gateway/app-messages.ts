import {
  mcpAppDeadlines,
  mcpAppRequestProblem,
  CallFailed,
  Refusal,
} from "@nessa/client/internal"
import { appMessageText } from "../../application/app-message"
import type { ConversationAnswer, McpAppConversation } from "../../application/ports"
import { contentText } from "../../model/messages"
import type { AppGateway } from "./app-gateway"
import { answerFor } from "./mcp-app-server"

export type AppConversationCalls = Pick<
  AppGateway,
  "sendMcpAppMessage" | "setMcpAppModelContext"
>

const taken: ConversationAnswer = { kind: "ok", result: {} }

const unsent: ConversationAnswer = { kind: "failed" }

function answered(error: unknown): ConversationAnswer {
  const answer = answerFor(error, "conversation")
  const certain =
    (error instanceof Refusal || error instanceof CallFailed) && error.applied === "no"
  if (certain || answer.kind === "failed") return answer
  return { kind: "uncertain", serverGone: answer.kind === "server-gone" }
}

export function gatewayAppConversation(
  gateway: AppConversationCalls,
): McpAppConversation {
  const updating = new Map<string, Promise<unknown>>()
  const inTurn = (
    mount: string,
    signal: AbortSignal,
    update: () => Promise<ConversationAnswer>,
  ): Promise<ConversationAnswer> => {
    const sent = (updating.get(mount) ?? Promise.resolve()).then(() =>
      signal.aborted ? unsent : update(),
    )
    const settled = sent.then(
      () => undefined,
      () => undefined,
    )
    updating.set(mount, settled)
    void settled.then(() => {
      if (updating.get(mount) === settled) updating.delete(mount)
    })
    return sent
  }

  return {
    within: mcpAppDeadlines.callToolMs,

    async sendMessage(address, content) {
      const message = appMessageText(content)
      if (message.kind === "invalid") return message
      try {
        await gateway.sendMcpAppMessage({
          sessionId: address.sessionId,
          mountId: address.app,
          server: address.server,
          text: message.text,
        })
        return taken
      } catch (error) {
        return answered(error)
      }
    },

    async updateModelContext(address, context, signal) {
      const text = contentText(context.content ?? [])
      const update = {
        ...(text ? { text } : {}),
        ...(context.structuredContent
          ? { structuredContentJson: JSON.stringify(context.structuredContent) }
          : {}),
      }
      const problem = mcpAppRequestProblem.context(update)
      if (problem) return { kind: "invalid", reason: problem }
      return inTurn(address.app.instanceId, signal, async () => {
        try {
          await gateway.setMcpAppModelContext({
            sessionId: address.sessionId,
            mountId: address.app,
            server: address.server,
            ...update,
          })
          return taken
        } catch (error) {
          return answered(error)
        }
      })
    },
  }
}
