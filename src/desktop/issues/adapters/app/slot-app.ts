import {
  issueRefusal,
  type IssueSlotCall,
  type IssueSlotPage,
} from "@nessa/client/internal"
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

function slotCallOf(tool: string, args: JsonObject): IssueSlotCall {
  return { ...args, tool } as unknown as IssueSlotCall
}

function answerOf(error: unknown): ServerAnswer {
  switch (issueRefusal(error)) {
    case "issue_slot_closed":
      return {
        kind: "refused",
        reason: "This page has closed. Open the issue again to use it.",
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
      try {
        const done = await deps.slotCall({
          page: read.pageId,
          call: slotCallOf(tool, args),
        })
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
          executionId: `${read.pageId}:v${read.issueVersion}`,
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
