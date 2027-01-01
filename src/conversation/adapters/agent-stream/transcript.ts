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
  isPlanCall,
  isViewCall,
  joinedByTurn,
  type Turn,
  type UserTurn,
  unmarked,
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
type ToolEntry = ConversationView["tools"][number]

type ParsedToolCache = {
  rawInput: string
  input: JsonValue
  rawStructured: string | undefined
  structured: JsonValue
}

const parsedToolCache = new WeakMap<ToolEntry, ParsedToolCache>()

function parseJsonValue(json: string | undefined): JsonValue {
  if (json === undefined) return null
  try {
    return JSON.parse(json) as JsonValue
  } catch {
    return null
  }
}

function parseToolInput(raw: string): JsonValue {
  if (!raw) return null
  try {
    return JSON.parse(raw) as JsonValue
  } catch {
    return raw
  }
}

function parsedToolPayloads(tool: ToolEntry): ParsedToolCache {
  const cached = parsedToolCache.get(tool)
  if (
    cached &&
    cached.rawInput === tool.input &&
    cached.rawStructured === tool.structuredContent
  ) {
    return cached
  }
  const next: ParsedToolCache = {
    rawInput: tool.input,
    input: parseToolInput(tool.input),
    rawStructured: tool.structuredContent,
    structured: parseJsonValue(tool.structuredContent),
  }
  parsedToolCache.set(tool, next)
  return next
}

type CachedTurnEvents = {
  sessionId: string
  joined: readonly UserTurn[] | undefined
  usedTools: readonly (ToolEntry | undefined)[]
  events: readonly AgentEvent[]
}

const turnEventsCache = new WeakMap<Turn, CachedTurnEvents>()

function sameList<T>(a: readonly T[] | undefined, b: readonly T[] | undefined): boolean {
  if (a === b) return true
  if (!a || !b || a.length !== b.length) return false
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) return false
  }
  return true
}

export function agentTranscript(
  sessionId: string,
  turns: readonly Turn[],
  tools: ConversationView["tools"],
): Transcript {
  const events: AgentEvent[] = []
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
  const toolsByExecution = new Map<string, Map<string, ToolEntry>>()
  for (const tool of tools) {
    if (isPlanCall(tool) || isViewCall(tool)) continue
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
        events.push({
          id: turn.id,
          sessionId,
          seq: events.length,
          ts: null,
          agentPath: [],
          payload: {
            type: "user_message",
            text: contentText(turn.content),
            synthetic: false,
          },
          raw: null,
        })
      continue
    }
    if (turn.status === "injected") continue
    const joined =
      turn.turnId === undefined ? undefined : steeringByTarget.get(turn.turnId)
    const turnTools =
      turn.turnId !== undefined ? toolsByExecution.get(turn.turnId) : undefined
    const usedTools: (ToolEntry | undefined)[] = []
    for (const part of turn.parts) {
      if (part.kind === "tool") usedTools.push(turnTools?.get(part.toolId))
    }
    const cached = turnEventsCache.get(turn)
    if (
      cached &&
      cached.sessionId === sessionId &&
      sameList(cached.joined, joined) &&
      sameList(cached.usedTools, usedTools)
    ) {
      for (const event of cached.events) {
        events.push(
          event.seq === events.length ? event : { ...event, seq: events.length },
        )
      }
      continue
    }
    const turnEvents: AgentEvent[] = []
    const push = (id: string, payload: AgentEventPayload, raw: JsonValue = null) => {
      const event: AgentEvent = {
        id,
        sessionId,
        seq: events.length + turnEvents.length,
        ts: null,
        agentPath: [],
        payload,
        raw,
      }
      turnEvents.push(event)
    }
    const runs = answerRuns(turn.parts, joined)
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
    const flush = (writing = false) => {
      const { text: words, notes } =
        bufferKind === "text"
          ? unmarked(buffered, writing)
          : { text: buffered, notes: [] }
      if (notes.length)
        push(
          `${turn.id}:${bufferOffset}:notes`,
          { type: "reasoning", text: `${notes.join("\n\n")}\n\n`, block: null },
          execution,
        )
      if (words && (words === buffered || words.trim()))
        push(
          `${turn.id}:${bufferOffset}`,
          {
            type: bufferKind === "text" ? "assistant_text" : "reasoning",
            text: words,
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
            part.noticeKind === "hook" ||
            part.noticeKind === "deadline" ||
            part.noticeKind === "question"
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
        const { input, structured } = parsedToolPayloads(tool)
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
              structured,
              images: [],
            },
          })
      }
    }
    flush(execution.activityRunning)
    if (turn.status && !["running", "queued"].includes(turn.status)) {
      const rawCost =
        turn.usage?.costCurrency?.toUpperCase() === "USD" &&
        turn.usage.costAmount !== undefined
          ? Number.parseFloat(turn.usage.costAmount.replace(/^\$/, ""))
          : Number.NaN
      const totalCostUsd = Number.isFinite(rawCost) ? rawCost : undefined
      const hasAnyToken =
        turn.usage?.inputTokens !== undefined ||
        turn.usage?.outputTokens !== undefined ||
        turn.usage?.reasoningTokens !== undefined ||
        turn.usage?.cacheReadTokens !== undefined
      const totalTokens = hasAnyToken
        ? (turn.usage?.inputTokens ?? 0) +
          (turn.usage?.outputTokens ?? 0) +
          (turn.usage?.reasoningTokens ?? 0) +
          (turn.usage?.cacheReadTokens ?? 0)
        : null
      const usage = turn.usage
        ? {
            totalTokens,
            inputTokens: turn.usage.inputTokens ?? null,
            outputTokens: turn.usage.outputTokens ?? null,
            cacheReadTokens: turn.usage.cacheReadTokens ?? null,
            cacheCreationTokens: null,
            reasoningTokens: turn.usage.reasoningTokens ?? null,
            ...(totalCostUsd === undefined ? {} : { totalCostUsd }),
          }
        : null
      const startMs = turn.startedAtMs ?? turn.submittedAtMs
      const durationMs =
        turn.endedAtMs !== undefined && startMs !== undefined
          ? Math.max(0, turn.endedAtMs - startMs)
          : null
      const deniedCount = turn.permissionDenials ?? 0
      const deniedTools =
        deniedCount > 0
          ? usedTools
              .filter(
                (t): t is ToolEntry =>
                  t !== undefined && (t.status === "failed" || t.status === "denied"),
              )
              .slice(0, deniedCount)
          : []
      const permissionDenials = [
        ...deniedTools.map((t) => ({
          toolName: t.title,
          callId: t.toolId,
          input: parseToolInput(t.input),
        })),
        ...Array.from(
          { length: Math.max(0, deniedCount - deniedTools.length) },
          (_, idx) => ({
            toolName: "permission",
            callId: `${turn.id}:denied:${idx + 1}`,
            input: null,
          }),
        ),
      ]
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
          finalText: turn.text || null,
          usage,
          durationMs,
          numTurns: turn.usage || durationMs !== null || deniedCount > 0 ? 1 : null,
          permissionDenials,
        },
        execution,
      )
    }
    turnEventsCache.set(turn, {
      sessionId,
      joined,
      usedTools,
      events: turnEvents,
    })
    for (const event of turnEvents) events.push(event)
  }
  const builder = new TranscriptBuilder({ sessionId })
  builder.push(events)
  return builder.snapshot({ live: true })
}
