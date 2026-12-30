import type {
  AgentEvent,
  AgentEventPayload,
  JsonValue,
  ToolKind,
} from "@nessalabs/agent-stream"
import { TranscriptBuilder, type Transcript } from "@nessalabs/agent-stream/transcript"
import {
  answerRuns,
  contentText,
  isViewCall,
  joinedByTurn,
  type Turn,
  type UserTurn,
} from "../../model"
import type { ConversationView } from "../../application/view"

function toolKind(kind: string): ToolKind {
  switch (kind) {
    case "read":
      return "file_read"
    case "edit":
    case "delete":
    case "move":
      return "file_edit"
    case "search":
      return "search"
    case "fetch":
      return "web"
    case "execute":
      return "shell"
    case "think":
      return "plan"
    default:
      return "other"
  }
}
function structured(json: string | undefined): JsonValue {
  if (json === undefined) return null
  try {
    return JSON.parse(json) as JsonValue
  } catch {
    return null
  }
}
export function agentTranscript(
  sessionId: string,
  turns: readonly Turn[],
  tools: ConversationView["tools"],
): Transcript {
  const events: AgentEvent[] = []
  const push = (id: string, payload: AgentEventPayload, raw: JsonValue = null) => {
    events.push({
      id,
      sessionId,
      seq: events.length,
      ts: null,
      agentPath: [],
      payload,
      raw,
    })
  }
  const answers = new Set<string>()
  for (const turn of turns) {
    if (
      turn.from === "assistant" &&
      turn.status !== "injected" &&
      turn.turnId !== undefined
    ) {
      answers.add(turn.turnId)
    }
  }
  const steeringByTarget = joinedByTurn(
    turns.filter((turn): turn is UserTurn => turn.from === "user"),
    answers,
  )
  const toolsByExecution = new Map<
    string,
    Map<string, ConversationView["tools"][number]>
  >()
  for (const tool of tools) {
    if (isViewCall(tool)) continue
    let byToolId = toolsByExecution.get(tool.turnId)
    if (!byToolId) {
      byToolId = new Map()
      toolsByExecution.set(tool.turnId, byToolId)
    }
    if (!byToolId.has(tool.toolId)) byToolId.set(tool.toolId, tool)
  }
  for (const turn of turns) {
    if (turn.from === "user") {
      if (turn.steeringTarget && answers.has(turn.steeringTarget)) continue
      if (turn.receipt !== "queued")
        push(turn.id, {
          type: "user_message",
          text: contentText(turn.content),
          synthetic: false,
        })
      continue
    }
    if (turn.status === "injected") continue
    const runs = answerRuns(
      turn.parts,
      turn.turnId === undefined ? undefined : steeringByTarget.get(turn.turnId),
    )
    const turnTools =
      turn.turnId !== undefined ? toolsByExecution.get(turn.turnId) : undefined
    let buffered = ""
    let bufferKind: "text" | "thought" = "text"
    let bufferOffset = 0
    let bufferMessageId: string | undefined
    const execution = {
      sourceTurnId: turn.id,
      executionId: turn.turnId ?? null,
      executionStatus: turn.status ?? null,
      activityRunning:
        turn.status === undefined || ["queued", "running"].includes(turn.status),
    }
    const flush = () => {
      if (buffered)
        push(
          `${turn.id}:${bufferOffset}`,
          {
            type: bufferKind === "text" ? "assistant_text" : "reasoning",
            text: buffered,
            block: bufferMessageId
              ? { messageId: bufferMessageId, index: bufferOffset }
              : null,
          },
          execution,
        )
      buffered = ""
    }
    for (const run of runs) {
      flush()
      for (const input of run.joined)
        push(input.id, {
          type: "user_message",
          text: contentText(input.content),
          synthetic: false,
        })
      for (const part of run.parts) {
        if (part.kind === "local_notice") {
          flush()
          const noticeId = part.noticeId
          if (!noticeId) throw new Error("Local notice has no identity")
          const noticeKind =
            part.noticeKind === "hook" || part.noticeKind === "deadline"
              ? part.noticeKind
              : "review"
          push(
            `${turn.id}:notice:${noticeKind}:${noticeId}`,
            {
              type: "unknown",
              wireType: "nessa.local_review_declined",
              subtype: null,
            },
            {
              ...execution,
              localNotice: {
                id: noticeId,
                kind: noticeKind,
                text: part.text,
                ...(part.skipped
                  ? {
                      skipped: {
                        toolId: part.skipped.toolId,
                        toolName: part.skipped.toolName,
                      },
                    }
                  : {}),
              },
            },
          )
          continue
        }
        if (part.kind !== "tool") {
          if (
            buffered &&
            (bufferKind !== part.kind || bufferMessageId !== part.messageId)
          )
            flush()
          if (!buffered) bufferOffset = part.offset
          bufferMessageId = part.messageId
          bufferKind = part.kind
          buffered += part.text
          continue
        }
        const tool = turnTools?.get(part.toolId)
        if (!tool) {
          if (bufferMessageId === undefined) flush()
          continue
        }
        flush()
        const callId = JSON.stringify([tool.turnId, tool.toolId])
        let input: JsonValue = tool.input || null
        if (tool.input) {
          try {
            input = JSON.parse(tool.input) as JsonValue
          } catch (ignored) {
            void ignored
          }
        }
        push(
          `${callId}:start`,
          {
            type: "tool_call_started",
            callId,
            name: tool.title,
            kind: toolKind(tool.kind),
            title: tool.title,
            input,
          },
          { ...tool, ...execution },
        )
        if (tool.status === "completed" || tool.status === "failed")
          push(`${callId}:result`, {
            type: "tool_call_completed",
            callId,
            result: {
              text: tool.details,
              isError: tool.status === "failed",
              structured: structured(tool.structuredContent),
              images: [],
            },
          })
      }
    }
    flush()
    if (turn.status && !["running", "queued"].includes(turn.status)) {
      push(
        `${turn.id}:end`,
        {
          type: "turn_completed",
          status:
            turn.status === "completed"
              ? "completed"
              : turn.status === "cancelled"
                ? "interrupted"
                : "error",
          stopReason: turn.status,
          terminalReason: turn.status,
          finalText: null,
          usage: null,
          durationMs: null,
          numTurns: null,
          permissionDenials: [],
        },
        execution,
      )
    }
  }
  const builder = new TranscriptBuilder({ sessionId })
  builder.push(events)
  return builder.snapshot({ live: true })
}
