import {
  answeredOf,
  isBrowserTool,
  lineDelta,
  jsonObject,
  mcpInput,
  nessaShellNames,
  reasonIn,
} from "../../../../conversation"
import {
  clientDueAtMs,
  type SessionTool,
  type SessionToolChange,
  type SessionToolStep,
} from "@nessa/client/internal"
import { NESSA_AGENT_TOOLS } from "../../../../conversation"
import { answeredThreadId, isChatId } from "../../model/chat-id"
import type { StepDiff, StepKind, StepPart, StepStatus } from "../../model/transcript"

export function stepKind(kind: SessionTool["kind"]): StepKind {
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

export function stepDiff(changes: readonly SessionToolChange[]): StepDiff | undefined {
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

function isNessaShell(tool: SessionTool): boolean {
  return tool.mcp
    ? tool.mcp.server === "nessa" && tool.mcp.tool === "shell"
    : nessaShellNames.has(tool.title)
}

export function shellReason(tool: SessionTool): string | undefined {
  if (!isNessaShell(tool)) return undefined
  const args = jsonObject(tool.mcp?.argumentsJson) ?? mcpInput(jsonObject(tool.input))
  return reasonIn(args)
}

const threadTools: ReadonlySet<string> = new Set([
  "create_thread",
  "send_message",
  "subscribe",
  "stop_thread",
  "open_thread",
  "focus_pane",
  "close_pane",
  "close_thread",
])

const prefixedAgentTool = /^mcp__nessa[-_]agents__([a-z_]+)$/

function agentTool(tool: SessionTool): string | undefined {
  return tool.mcp
    ? tool.mcp.server === NESSA_AGENT_TOOLS
      ? tool.mcp.tool
      : undefined
    : (prefixedAgentTool.exec(tool.title)?.[1] ?? tool.title)
}

function threadTool(tool: SessionTool): string | undefined {
  const name = agentTool(tool)
  return name !== undefined && threadTools.has(name) ? name : undefined
}

export function namedThread(tool: SessionTool): string | undefined {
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

function subagentStep(
  step: SessionToolStep,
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
  tool: SessionTool,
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
  const browser = browserAnswer(tool)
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
    ...(browser ? { browser } : {}),
  }
}

export function browserAnswer(tool: SessionTool): StepPart["browser"] {
  const name = agentTool(tool)
  if (name === undefined || !isBrowserTool(name)) return undefined
  const result =
    tool.structuredContent !== undefined
      ? jsonObject(tool.structuredContent)
      : (jsonObject(tool.details) ?? wrappedObject(tool.details))
  const answered = answeredOf(result)
  if (answered === undefined) return undefined
  const args = jsonObject(tool.mcp?.argumentsJson) ?? jsonObject(tool.input)
  const site = browserSite(result) ?? browserSite(mcpInput(args) ?? args)
  return { tool: name, answered, ...(site ? { site } : {}) }
}

function wrappedObject(text: string | undefined): Record<string, unknown> | undefined {
  if (!text) return undefined
  try {
    const value: unknown = JSON.parse(text)
    if (!Array.isArray(value)) return undefined
    const first: unknown = value[0]
    if (!first || typeof first !== "object") return undefined
    const inner = (first as Record<string, unknown>).text
    return typeof inner === "string" ? jsonObject(inner) : undefined
  } catch {
    return undefined
  }
}

function browserSite(record: Record<string, unknown> | undefined): string | undefined {
  if (!record) return undefined
  const site = Object.hasOwn(record, "site") ? record["site"] : undefined
  if (typeof site === "string" && site !== "") return hostOrSelf(site)
  const url = Object.hasOwn(record, "url") ? record["url"] : undefined
  return typeof url === "string" && url !== "" ? hostOrSelf(url) : undefined
}

function hostOrSelf(text: string): string | undefined {
  if (!URL.canParse(text)) return text
  return new URL(text).hostname || undefined
}
