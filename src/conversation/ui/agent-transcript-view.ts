import type { AgentEvent, JsonValue } from "@nessalabs/agent-stream"
import {
  isToolGroup,
  type Transcript,
  type Turn,
} from "@nessalabs/agent-stream/transcript"
import type { SkippedAsk } from "../model/skipped-ask"
import { toolInputShown, toolWords, type CalledTool } from "../model/tool-input"

export type AgentToolView = {
  callId: string
  title: string
  kind: string
  status: string
  input: string
  details: string
}
export type WorkStep = {
  key: string
  text?: string
  thought?: string
  tool?: AgentToolView
}
export type AgentTurnContentView = {
  key: string
  text?: string
  work?: WorkStep[]
  running?: boolean
  notice?: string
  skipped?: SkippedAsk
  questionNotice?: string
}
function rawText(raw: JsonValue, key: string): string {
  if (raw === null || Array.isArray(raw) || typeof raw !== "object") return ""
  if (!Object.hasOwn(raw, key)) return ""
  return typeof raw[key] === "string" ? raw[key] : ""
}
function calledOn(raw: JsonValue): Pick<CalledTool, "mcp"> {
  if (raw === null || Array.isArray(raw) || typeof raw !== "object") return {}
  if (!Object.hasOwn(raw, "mcp")) return {}
  const mcp = raw.mcp ?? null
  const server = rawText(mcp, "server")
  const tool = rawText(mcp, "tool")
  const argumentsJson = rawText(mcp, "argumentsJson")
  return server && tool ? { mcp: { server, tool, argumentsJson } } : {}
}
type ExecutionMetadata = {
  sourceTurnId: string
  executionId: string | null
  executionStatus: string | null
  activityRunning: boolean
}
function nullableRawText(raw: Record<string, JsonValue>, key: string): string | null {
  const value = raw[key]
  if (value === null || typeof value === "string") return value
  throw new Error("Transcript event has invalid source execution metadata")
}
function noticeContentKey(kind: string, id: string): string {
  if (kind === "hook") return `notice:hook:${id}`
  if (kind === "deadline") return `notice:deadline:${id}`
  if (kind === "question") return `notice:question:${id}`
  return `notice:${id}`
}
function localNotice(
  raw: JsonValue,
): { id: string; kind: string; text: string; skipped?: SkippedAsk } | undefined {
  if (raw === null || Array.isArray(raw) || typeof raw !== "object") return undefined
  const value = raw.localNotice
  if (value === null || Array.isArray(value) || typeof value !== "object")
    return undefined
  if (!Object.hasOwn(value, "id") || !Object.hasOwn(value, "text")) return undefined
  if (typeof value.id !== "string" || typeof value.text !== "string") return undefined
  const kind =
    Object.hasOwn(value, "kind") &&
    (value.kind === "hook" || value.kind === "deadline" || value.kind === "question")
      ? value.kind
      : "review"
  const skipped = Object.hasOwn(value, "skipped")
    ? skippedAskOf(value.skipped ?? null)
    : undefined
  return { id: value.id, kind, text: value.text, ...(skipped ? { skipped } : {}) }
}
function skippedAskOf(raw: JsonValue): SkippedAsk | undefined {
  const toolId = rawText(raw, "toolId")
  const toolName = rawText(raw, "toolName")
  return toolId && toolName ? { toolId, toolName } : undefined
}
function executionMetadata(events: readonly AgentEvent[]): ExecutionMetadata | undefined {
  const productEvents = events.filter(
    ({ payload, raw }) =>
      ["assistant_text", "reasoning", "tool_call_started", "turn_completed"].includes(
        payload.type,
      ) ||
      (payload.type === "unknown" && localNotice(raw) !== undefined),
  )
  if (productEvents.length === 0) return undefined
  const facts = productEvents.map(({ raw }) => {
    if (raw === null || Array.isArray(raw) || typeof raw !== "object")
      throw new Error("Transcript event is missing source execution metadata")
    const sourceTurnId = rawText(raw, "sourceTurnId")
    const activityRunning = raw.activityRunning
    if (!sourceTurnId || typeof activityRunning !== "boolean")
      throw new Error("Transcript event is missing source execution metadata")
    return {
      sourceTurnId,
      executionId: nullableRawText(raw, "executionId"),
      executionStatus: nullableRawText(raw, "executionStatus"),
      activityRunning,
    }
  })
  const [first, ...rest] = facts
  if (!first) return undefined
  if (
    rest.some(
      (fact) =>
        fact.sourceTurnId !== first.sourceTurnId ||
        fact.executionId !== first.executionId ||
        fact.executionStatus !== first.executionStatus ||
        fact.activityRunning !== first.activityRunning,
    )
  )
    throw new Error("Transcript row combines different execution metadata")
  return first
}
function findFinalEvent(
  events: readonly AgentEvent[],
  start: number,
  end: number,
  finalText: string | null,
): AgentEvent | undefined {
  if (finalText === null || events.length === 0) return undefined
  let index = events.length - 1
  if (Number.isFinite(end)) {
    let lo = 0
    let hi = events.length - 1
    index = -1
    while (lo <= hi) {
      const mid = (lo + hi) >>> 1
      const midEvent = events[mid]
      if (midEvent && midEvent.seq < end) {
        index = mid
        lo = mid + 1
      } else {
        hi = mid - 1
      }
    }
  }
  for (let i = index; i >= 0; i--) {
    const event = events[i]
    if (!event) continue
    if (event.seq < start) break
    if (
      event.seq < end &&
      event.payload.type === "assistant_text" &&
      event.payload.text === finalText
    ) {
      return event
    }
  }
  return undefined
}
export function agentTurnView(
  turn: Turn,
  transcript: Transcript,
  turnIndex: number = transcript.turns.indexOf(turn),
) {
  const events: AgentEvent[] = turn.work.flatMap((item) =>
    isToolGroup(item) ? [...item.calls] : [item],
  )
  events.sort((left, right) => left.seq - right.seq)
  const nextTurn = turnIndex >= 0 ? transcript.turns[turnIndex + 1] : undefined
  const start = turn.prompt?.seq ?? events[0]?.seq ?? -1
  const end = nextTurn?.prompt?.seq ?? turn.completed?.seq ?? Infinity
  const finalEvent = findFinalEvent(transcript.events, start, end, turn.finalText)
  const toolsByCallId = new Map<string, AgentToolView>()
  for (const { payload, raw } of events) {
    if (payload.type !== "tool_call_started" || toolsByCallId.has(payload.callId))
      continue
    const result = transcript.resultByCallId.get(payload.callId)
    const input =
      rawText(raw, "input") ||
      (typeof payload.input === "string"
        ? payload.input
        : payload.input === null
          ? ""
          : JSON.stringify(payload.input, null, 2))
    const called = { title: payload.title, input, ...calledOn(raw) }
    toolsByCallId.set(payload.callId, {
      callId: payload.callId,
      title: toolWords(called),
      kind: payload.kind,
      status: result
        ? result.isError
          ? "failed"
          : "completed"
        : rawText(raw, "executionStatus") === "cancelled"
          ? "stopped"
          : rawText(raw, "status") === "pending" || rawText(raw, "status") === "running"
            ? rawText(raw, "status")
            : transcript.abandonedCallIds.has(payload.callId)
              ? "stopped"
              : rawText(raw, "status") || "running",
      input: toolInputShown(called),
      details: result?.text ?? rawText(raw, "details"),
    })
  }
  const content: AgentTurnContentView[] = []
  let steps: WorkStep[] = []
  const execution = executionMetadata([
    ...events,
    ...(turn.completed ? [turn.completed] : []),
  ])
  let thinking: { key: string; text: string } | null = null
  const flushThought = () => {
    const text = thinking?.text.trim()
    if (thinking && text) steps.push({ key: thinking.key, thought: text })
    thinking = null
  }
  const flushWork = () => {
    flushThought()
    const first = steps[0]
    if (!first) return
    if (!execution) throw new Error("Turn activity has no execution metadata")
    content.push({
      key: `${turn.key}:work:${first.key}`,
      work: steps,
      running: execution.activityRunning,
    })
    steps = []
  }
  for (const event of events) {
    const payload = event.payload
    if (payload.type === "reasoning") {
      if (thinking) thinking.text += payload.text
      else thinking = { key: event.id, text: payload.text }
      continue
    }
    if (payload.type === "assistant_text" || payload.type === "tool_call_started")
      flushThought()
    if (
      payload.type === "assistant_text" &&
      event.id !== finalEvent?.id &&
      payload.text.trim()
    )
      steps.push({ key: event.id, text: payload.text })
    if (payload.type === "tool_call_started") {
      const tool = toolsByCallId.get(payload.callId)
      if (tool) steps.push({ key: event.id, tool })
    }
    if (payload.type === "unknown") {
      const notice = localNotice(event.raw)
      if (notice) {
        flushWork()
        content.push({
          key: noticeContentKey(notice.kind, notice.id),
          notice: notice.text,
          ...(notice.skipped ? { skipped: notice.skipped } : {}),
          ...(notice.kind === "question" ? { questionNotice: notice.id } : {}),
        })
      }
    }
  }
  flushWork()
  if (turn.finalText !== null)
    content.push({ key: `${turn.key}:answer`, text: turn.finalText })
  const completed = turn.completed?.payload
  return {
    content,
    sourceTurnId: execution?.sourceTurnId,
    key: turn.key,
    promptId: turn.prompt?.id,
    status:
      completed?.type === "turn_completed"
        ? (completed.terminalReason ?? completed.status)
        : "running",
  }
}
