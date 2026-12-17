import { issueRefusal, type IssueSlotCall, type IssueSlotPage } from "@nessa/client"
import type {
  CallRead,
  JsonObject,
  McpAppCalls,
  McpAppServer,
  ServerAnswer,
} from "../../../widgets"

const appMime = "text/html;profile=mcp-app"

const callWithin = 30_000

export const slotTool = "issue.details"

export interface SlotPageRead {
  readonly issueId: string
  readonly issueVersion: number
  readonly pageId: string
  readonly page: IssueSlotPage
}

export interface SlotAppDeps {
  readonly slotCall: (params: {
    page: string
    call: IssueSlotCall
  }) => Promise<{ outcome: string; comment?: string }>
}

export function slotServer(issueId: string): string {
  return `issue-slot:${issueId}`
}

export function slotInput(page: IssueSlotPage): JsonObject | undefined {
  try {
    const value: unknown = JSON.parse(page.inputJson)
    return value !== null && typeof value === "object" && !Array.isArray(value)
      ? (value as JsonObject)
      : undefined
  } catch {
    return undefined
  }
}

export function slotCallOf(tool: string, args: JsonObject): IssueSlotCall | undefined {
  const keys = Object.keys(args).sort().join(",")
  if (tool === "provider_comment") {
    const body = args["body"]
    return keys === "body" && typeof body === "string" ? { tool, body } : undefined
  }
  if (tool === "provider_react") {
    if (keys !== "on,reaction,target") return undefined
    const { on, reaction, target } = args
    if (typeof on !== "boolean" || typeof reaction !== "string") return undefined
    if (target === null || typeof target !== "object" || Array.isArray(target))
      return undefined
    const shape = target as Record<string, unknown>
    const targetKeys = Object.keys(shape).sort().join(",")
    if (shape["kind"] === "issue" && targetKeys === "kind")
      return { tool, target: { kind: "issue" }, reaction, on }
    if (
      shape["kind"] === "comment" &&
      targetKeys === "comment,kind" &&
      typeof shape["comment"] === "string"
    )
      return {
        tool,
        target: { kind: "comment", comment: shape["comment"] },
        reaction,
        on,
      }
    return undefined
  }
  return undefined
}

function answerOf(error: unknown): ServerAnswer {
  switch (issueRefusal(error)) {
    case "issue_slot_closed":
      return {
        kind: "refused",
        reason: "This page is closed: the issue's source changed.",
      }
    case "issue_source_stale":
      return {
        kind: "refused",
        reason: "The issue's source changed since this page opened.",
      }
    case "issue_not_found":
      return { kind: "refused", reason: "The issue is gone." }
    case "issue_not_permitted":
      return { kind: "refused", reason: "You may not do that on this issue." }
    case "invalid_request":
      return { kind: "refused", reason: "Only a comment or a reaction on this issue." }
    default:
      return { kind: "failed" }
  }
}

export function slotAppServer(read: SlotPageRead, deps: SlotAppDeps): McpAppServer {
  return {
    callWithin,
    async readResource(_address, uri) {
      if (uri !== read.page.uri)
        return { kind: "refused", reason: "A slot page reads only itself." }
      return {
        kind: "ok",
        result: {
          contents: [
            {
              uri: read.page.uri,
              mimeType: appMime,
              text: read.page.html,
              ...(read.page.prefersBorder === undefined
                ? {}
                : { _meta: { ui: { prefersBorder: read.page.prefersBorder } } }),
            },
          ],
        },
      }
    },
    async callTool(_address, tool, args) {
      const call = slotCallOf(tool, args)
      if (!call)
        return { kind: "refused", reason: "Only a comment or a reaction on this issue." }
      try {
        const done = await deps.slotCall({ page: read.pageId, call })
        const structured: JsonObject = {
          outcome: done.outcome,
          ...(done.comment === undefined ? {} : { comment: done.comment }),
        }
        return {
          kind: "ok",
          result: {
            content: [{ type: "text", text: done.outcome }],
            structuredContent: structured,
          },
        }
      } catch (error) {
        return answerOf(error)
      }
    },
    release: async () => undefined,
  }
}

export function slotAppCalls(read: SlotPageRead): McpAppCalls {
  const input = slotInput(read.page)
  const known: CallRead = input
    ? {
        kind: "known",
        call: {
          sessionId: slotServer(read.issueId),
          executionId: `v${read.issueVersion}`,
          toolId: slotTool,
          tool: slotTool,
          resourceUri: read.page.uri,
          phase: {
            kind: "done",
            arguments: input,
            result: { content: [], structuredContent: input },
          },
        },
      }
    : { kind: "missing" }
  return {
    read: () => known,
    subscribe: () => () => undefined,
  }
}
