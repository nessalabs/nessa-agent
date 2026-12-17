import type {
  AgentEvent,
  AgentEventPayload,
  JsonValue,
  ToolKind,
} from "@nessalabs/agent-stream"
import { TranscriptBuilder, type Transcript } from "@nessalabs/agent-stream/transcript"
import { contentText, type Turn, type UserTurn } from "../../model"
import type { ConversationView } from "../../application/view"

/**
 * The provider's own word for what a call does, in the stream's vocabulary.
 * A title cannot stand in for it — "grep -l" and "Find" are both searches
 * and neither title says so — and an unsaid kind stays `other` rather than
 * being guessed at.
 */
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
/**
 * A tool's structured result, as the stream's JSON value. Absent — the
 * harness gave none, or the view could not carry it — is `null`, as is text
 * that is not JSON: the result's text is in `details` either way.
 */
function structured(json: string | undefined): JsonValue {
  if (json === undefined) return null
  try {
    return JSON.parse(json) as JsonValue
  } catch {
    return null
  }
}
/** Map a bounded replacement view, never append polling snapshots to a live log.
 * Provider offsets preserve observation order; steering offsets mark local admission.
 * Raw DTOs retain details the common contract does not model, such as partial output.
 */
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
      turn.executionId !== undefined
    ) {
      answers.add(turn.executionId)
    }
  }
  const steeringByTarget = new Map<string, (UserTurn & { steeringOffset: number })[]>()
  for (const turn of turns) {
    if (turn.from !== "user" || !turn.steeringTarget || !answers.has(turn.steeringTarget))
      continue
    if (turn.steeringOffset === undefined)
      throw new Error("Injected input has no observation offset")
    const entry = { ...turn, steeringOffset: turn.steeringOffset }
    const list = steeringByTarget.get(turn.steeringTarget)
    if (list) list.push(entry)
    else steeringByTarget.set(turn.steeringTarget, [entry])
  }
  for (const list of steeringByTarget.values()) {
    if (list.length > 1) list.sort((a, b) => a.steeringOffset - b.steeringOffset)
  }
  const toolsByExecution = new Map<
    string,
    Map<string, ConversationView["tools"][number]>
  >()
  for (const tool of tools) {
    let byToolId = toolsByExecution.get(tool.executionId)
    if (!byToolId) {
      byToolId = new Map()
      toolsByExecution.set(tool.executionId, byToolId)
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
    const inputs =
      turn.executionId !== undefined ? (steeringByTarget.get(turn.executionId) ?? []) : []
    const turnTools =
      turn.executionId !== undefined ? toolsByExecution.get(turn.executionId) : undefined
    let inputIndex = 0
    let buffered = ""
    let bufferKind: "text" | "thought" = "text"
    let bufferOffset = 0
    let bufferMessageId: string | undefined
    const execution = {
      sourceTurnId: turn.id,
      executionId: turn.executionId ?? null,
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
    const insertInputs = (offset: number) => {
      while (inputIndex < inputs.length) {
        const input = inputs[inputIndex]
        if (!input) break
        if (input.steeringOffset > offset) break
        flush()
        push(input.id, {
          type: "user_message",
          text: contentText(input.content),
          synthetic: false,
        })
        inputIndex++
      }
    }
    for (const part of turn.parts) {
      insertInputs(part.offset)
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
            localNotice: { id: noticeId, kind: noticeKind, text: part.text },
          },
        )
        continue
      }
      if (part.kind !== "tool") {
        if (buffered && (bufferKind !== part.kind || bufferMessageId !== part.messageId))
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
      const callId = JSON.stringify([tool.executionId, tool.toolId])
      let input: JsonValue = tool.input || null
      if (tool.input) {
        try {
          input = JSON.parse(tool.input) as JsonValue
        } catch {
          /* exact plain text */
        }
      }
      // The gateway gives a tool call one part (nessa-protocol tests/conversation/tool_parts.rs),
      // so its start, and its result once it has one, are told here.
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
    flush()
    insertInputs(Infinity)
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
