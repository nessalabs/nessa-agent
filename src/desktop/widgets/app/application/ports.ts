import type { PageContext } from "../model/host-context"
import type { DownloadFile } from "../model/messages"
import type { JsonObject } from "../model/json-rpc"
import type { AppCall } from "../model/tool-call"

export type ServerAnswer =
  | { readonly kind: "ok"; readonly result: JsonObject }
  | { readonly kind: "refused"; readonly reason: string }
  | { readonly kind: "server-gone" }
  | { readonly kind: "busy" }
  | { readonly kind: "failed"; readonly error?: ServerError }

export interface ServerError {
  readonly code: number
  readonly message: string
}

export interface AppAddress {
  readonly sessionId: string
  readonly server: string
  readonly app: {
    readonly turnId: string
    readonly toolId: string
    readonly instanceId: string
  }
}

export interface McpAppServer {
  readResource(
    address: AppAddress,
    uri: string,
    signal: AbortSignal,
  ): Promise<ServerAnswer>
  callTool(address: AppAddress, tool: string, args: JsonObject): Promise<ServerAnswer>
  release(address: AppAddress): Promise<void>
  readonly callWithin: number
}

export type CallRead =
  | { readonly kind: "unread" }
  | { readonly kind: "missing" }
  | { readonly kind: "known"; readonly call: AppCall }

export interface McpAppCalls {
  read(widgetId: string): CallRead
  subscribe(widgetId: string, listener: () => void): () => void
}

export type Delivered = "done" | "refused"

export type ConversationAnswer =
  | ServerAnswer
  | { readonly kind: "invalid"; readonly reason: string }
  | { readonly kind: "uncertain"; readonly serverGone: boolean }

export interface McpAppConversation {
  sendMessage(
    address: AppAddress,
    content: readonly JsonObject[],
  ): Promise<ConversationAnswer>
  updateModelContext(
    address: AppAddress,
    context: {
      readonly content?: readonly JsonObject[]
      readonly structuredContent?: JsonObject
    },
    signal: AbortSignal,
  ): Promise<ConversationAnswer>
  readonly within: number
}

export interface LinkOpener {
  open(url: string): Promise<Delivered>
}

export interface FileDownloader {
  download(files: readonly DownloadFile[]): Promise<Delivered>
}

export interface Timers {
  after(ms: number, run: () => void): () => void
}

export interface SandboxOrigin {
  readonly url: string
  readonly origin: string
}

export interface McpAppPorts {
  readonly server: McpAppServer
  readonly calls: McpAppCalls
  readonly conversation?: McpAppConversation
  readonly links?: LinkOpener
  readonly downloads?: FileDownloader
  readonly timers: Timers
  readonly newId: () => string
  readonly sandbox?: SandboxOrigin
  readonly hostInfo: { readonly name: string; readonly version: string }
  readonly page: () => PageContext
}
