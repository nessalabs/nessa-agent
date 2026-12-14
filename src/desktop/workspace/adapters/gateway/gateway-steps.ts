import {
  clientDueAtMs,
  type ConversationTool,
  type ConversationToolChange,
  type ConversationToolStep,
} from "@nessa/client"
import { NESSA_AGENT_TOOLS } from "../../model/agent-plan"
import { answeredThreadId, isChatId } from "../../model/chat-id"
import type { StepDiff, StepKind, StepPart, StepStatus } from "../../model/transcript"

/** What a tool call did, in the window's four kinds; the provider's other kinds read as run. */
export function stepKind(kind: ConversationTool["kind"]): StepKind {
  switch (kind) {
    case "read":
      return "read"
    case "edit":
    case "delete":
    case "move":
      return "edit"
    case "search":
    case "fetch":
      return "search"
    default:
      return "run"
  }
}

/**
 * Where a call is. The gateway says pending, running, completed or failed; a
 * call still pending or running once its turn ended never settled, so it is
 * `stopped`. Any status this window does not know reads as finished.
 */
function stepStatus(status: string, turnEnded: boolean): StepStatus {
  switch (status) {
    case "pending":
    case "running":
      return turnEnded ? "stopped" : status
    case "failed":
      return "failed"
    default:
      return "completed"
  }
}

/**
 * The file a call changed, as its trace draws it: the first the gateway
 * listed, a file the agent created read as empty before. The trace shows one
 * file's diff; the counts below are the call's across them all.
 */
export function stepDiff(
  changes: readonly ConversationToolChange[],
): StepDiff | undefined {
  const [first] = changes
  return (
    first && {
      filename: first.path,
      from: first.before ?? "",
      to: first.after,
      ...(first.cut ? { cut: true } : {}),
    }
  )
}

/**
 * Lines an edit added and removed, counting each line of one side the other
 * side does not also hold. A moved line counts as neither.
 */
export function lineDelta(diff: StepDiff): { added: number; removed: number } {
  // A file's closing newline ends its last line; it does not start another.
  const lines = (text: string) => (text === "" ? [] : text.replace(/\n$/, "").split("\n"))
  const before = new Map<string, number>()
  for (const line of lines(diff.from)) before.set(line, (before.get(line) ?? 0) + 1)
  let added = 0
  for (const line of lines(diff.to)) {
    const left = before.get(line) ?? 0
    if (left > 0) before.set(line, left - 1)
    else added++
  }
  let removed = 0
  for (const left of before.values()) removed += left
  return { added, removed }
}

/** A JSON object read from `text`, or `undefined` for anything else. */
function jsonObject(text: string | undefined): Record<string, unknown> | undefined {
  if (!text) return undefined
  try {
    const value: unknown = JSON.parse(text)
    return value && typeof value === "object" && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : undefined
  } catch {
    return undefined
  }
}

/**
 * The tool's own arguments in an agent's reported input: Codex wraps them as
 * `{server, tool, arguments}`, the others report them bare.
 */
function mcpInput(
  input: Record<string, unknown> | undefined,
): Record<string, unknown> | undefined {
  const inner = input?.arguments
  return typeof input?.server === "string" &&
    typeof input.tool === "string" &&
    inner &&
    typeof inner === "object" &&
    !Array.isArray(inner)
    ? (inner as Record<string, unknown>)
    : input
}

/**
 * Whether `tool` is a call to Nessa's own shell (`nessa-mcp`, served as
 * `nessa`). Claude and Codex name the server and tool; Opencode names
 * neither and titles the call `nessa_shell`.
 */
function isNessaShell(tool: ConversationTool): boolean {
  return tool.mcp
    ? tool.mcp.server === "nessa" && tool.mcp.tool === "shell"
    : tool.title === "nessa_shell"
}

/**
 * The few words the agent gave Nessa's shell for why it ran a command, which
 * the row shows in place of the tool's name. The arguments the gateway's
 * connection carried win over the agent's reported input, as for an app call
 * (`app-calls.ts`). The Input tab still shows the command. A call without one, or to any other tool, has none.
 */
export function shellReason(tool: ConversationTool): string | undefined {
  if (!isNessaShell(tool)) return undefined
  const args = jsonObject(tool.mcp?.argumentsJson) ?? mcpInput(jsonObject(tool.input))
  const reason = args?.reason
  return typeof reason === "string" && reason.trim() !== "" ? reason.trim() : undefined
}

/** Nessa's agent tools that are given a thread, or, `create_thread`, answer one. */
const threadTools = new Set([
  "create_thread",
  "send_message",
  "subscribe",
  "stop_thread",
  "open_thread",
  "focus_pane",
  "close_pane",
  "close_thread",
])

/** Claude's harness names an MCP call `mcp__<server>__<tool>`, its server's `-` as `_`. */
const claudeThreadTool = /^mcp__nessa[-_]agents__([a-z_]+)$/

/**
 * Which of Nessa's thread tools a call went to: by the server and tool the
 * gateway names, or, where the harness named no server, by the call's title,
 * as Nessa's shell is (`isNessaShell`).
 */
function threadTool(tool: ConversationTool): string | undefined {
  const name = tool.mcp
    ? tool.mcp.server === NESSA_AGENT_TOOLS
      ? tool.mcp.tool
      : undefined
    : (claudeThreadTool.exec(tool.title)?.[1] ?? tool.title)
  return name !== undefined && threadTools.has(name) ? name : undefined
}

/**
 * The thread a call to Nessa's thread tools is about, named on its step so the
 * row shows that thread's pill: the `threadId` it was given, or for a
 * `create_thread` that answered, the `threadId` of its structured answer. A
 * harness that does not pass that answer on leaves only its text, where the
 * same field is read. Any other call names none.
 */
export function namedThread(tool: ConversationTool): string | undefined {
  const name = threadTool(tool)
  if (name === undefined) return undefined
  const args = jsonObject(tool.mcp?.argumentsJson) ?? mcpInput(jsonObject(tool.input))
  const given = args?.threadId
  if (typeof given === "string" && isChatId(given)) return given
  if (name !== "create_thread" || tool.status !== "completed") return undefined
  if (tool.structuredContent !== undefined) {
    const answered = jsonObject(tool.structuredContent)?.threadId
    return typeof answered === "string" && isChatId(answered) ? answered : undefined
  }
  return answeredThreadId.exec(tool.details)?.[1]
}

/**
 * One tool call as a step of its message. Times cross from the gateway's
 * clock to this device's by the view's own `serverNowMs`, as a usage limit's
 * reset does, so a running call's bar and the device's clock agree.
 */
function subagentStep(
  step: ConversationToolStep,
  turnEnded: boolean,
  onClient: (ms: number | undefined) => number | undefined,
): StepPart {
  const startedAtMs = onClient(step.startedAtMs)
  const endedAtMs = onClient(step.endedAtMs)
  return {
    kind: "step",
    step: stepKind(step.kind),
    label: step.title,
    id: step.toolId,
    status: stepStatus(step.status, turnEnded),
    ...(startedAtMs !== undefined ? { startedAtMs } : {}),
    ...(endedAtMs !== undefined ? { endedAtMs } : {}),
  }
}

export function toolStep(
  tool: ConversationTool,
  clock: { turnEnded: boolean; serverNowMs: number; receivedAtMs: number },
): StepPart {
  const onClient = (ms: number | undefined) =>
    ms === undefined
      ? undefined
      : clientDueAtMs(ms, clock.serverNowMs, clock.receivedAtMs)
  const startedAtMs = onClient(tool.startedAtMs)
  const endedAtMs = onClient(tool.endedAtMs)
  const changes = tool.changes ?? []
  const diff = stepDiff(changes)
  const delta =
    tool.changesCut || changes.some((change) => change.cut)
      ? {}
      : changes
          .map((change) =>
            lineDelta({
              filename: change.path,
              from: change.before ?? "",
              to: change.after,
            }),
          )
          .reduce(
            (sum, each) => ({
              added: sum.added + each.added,
              removed: sum.removed + each.removed,
            }),
            {
              added: 0,
              removed: 0,
            },
          )
  const stepEnded = clock.turnEnded && !tool.backgroundTaskId
  const childEnded = stepEnded || tool.status === "completed" || tool.status === "failed"
  const childSteps = (tool.steps ?? []).map((step) =>
    subagentStep(step, childEnded, onClient),
  )
  const thread = namedThread(tool)
  return {
    kind: "step",
    step: stepKind(tool.kind),
    label: shellReason(tool) ?? tool.title,
    id: tool.toolId,
    status: stepStatus(tool.status, stepEnded),
    ...(thread ? { detail: thread } : {}),
    ...(tool.backgroundTaskId ? { backgroundTaskId: tool.backgroundTaskId } : {}),
    ...(startedAtMs !== undefined ? { startedAtMs } : {}),
    ...(endedAtMs !== undefined ? { endedAtMs } : {}),
    ...(tool.input ? { input: tool.input } : {}),
    ...(diff ? { diff, ...delta } : {}),
    ...(tool.details ? { output: tool.details } : {}),
    ...(childSteps.length > 0 ? { steps: childSteps } : {}),
    ...(tool.stepsCut ? { stepsCut: true } : {}),
  }
}
