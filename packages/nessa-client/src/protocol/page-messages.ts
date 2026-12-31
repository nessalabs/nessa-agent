import type { ComputeCloud } from "../generated/areas/machines/types.js"
import type { WindowShowParams } from "../generated/product.js"
import type { LiveFeedEnd } from "../domain/live-feed-end.js"

export const pageMessages = {
  call: "nessa/call",
  forget: "nessa/forget",
  follow: "nessa/follow",
  followHeard: "nessa/follow-heard",
  live: "nessa/live",
  open: "nessa/open",
  pick: "nessa/pick",
  ready: "nessa/ready",
  context: "nessa/app-context",
  command: "nessa/command",
  hostContext: "nessa/host-context",
} as const

export const pageSessionClosed = "app_session_closed"

export const pageTokensStyleId = "nessa-host-tokens"

export type PageReference = WindowShowParams

export interface PageContext {
  readonly view: string
  readonly place: "sidebar" | "pane" | "tab" | "newTab" | "focus"
  readonly at?: string
  readonly sessionId?: string
  readonly projectId?: string
}

export interface PageCommand {
  readonly id: string
  readonly reference: PageReference
}

export interface PageFollowTold {
  readonly ended: boolean
  readonly payload: { readonly followId: string }
}

export type PageLiveSaid =
  | { readonly type: "open"; readonly feed: string; readonly ticket: string }
  | { readonly type: "took" | "close"; readonly feed: string }

export type PageLiveTold =
  | {
      readonly type: "packet"
      readonly feed: string
      readonly packet: Uint8Array<ArrayBuffer>
    }
  | { readonly type: "ended"; readonly feed: string; readonly why: LiveFeedEnd }

export interface PageFolder {
  readonly machine: string
  readonly path: string
}

export interface PagePickedFolder extends PageFolder {
  readonly machineName: string
}

export interface PageModel {
  readonly provider: string
  readonly modelId: string
  readonly level?: string
}

export interface PagePickedModel extends PageModel {
  readonly name: string
  readonly agent: string
}

export type PageAccountService = ComputeCloud

export interface PagePickedAccount {
  readonly service: PageAccountService
}

export type PageAccess = "messages"

export interface PagePickedAccess {
  readonly to: PageAccess
}

export type PagePick =
  | {
      readonly kind: "folder"
      readonly asks?: string
      readonly start?: PageFolder
      readonly here?: boolean
    }
  | {
      readonly kind: "model"
      readonly value?: PageModel
    }
  | {
      readonly kind: "account"
      readonly service: PageAccountService
    }
  | {
      readonly kind: "access"
      readonly to: PageAccess
    }

export interface PagePicked {
  readonly folder: PagePickedFolder
  readonly model: PagePickedModel
  readonly account: PagePickedAccount
  readonly access: PagePickedAccess
}

export type PageTheme = "light" | "dark"

export interface PageHostContext {
  readonly theme: PageTheme
  readonly tokens: Readonly<Record<string, string>>
}

export function pageTokensCss({ theme, tokens }: PageHostContext): string {
  const entries = Object.entries(tokens)
    .map(([name, value]) => `${name}:${value};`)
    .join("")
  return `:root{color-scheme:${theme};${entries}}`
}
