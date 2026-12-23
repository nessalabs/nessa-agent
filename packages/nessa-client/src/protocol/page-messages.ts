import type { ReferenceOpenParams } from "../generated/product.js"

export const pageMessages = {
  call: "nessa/call",
  open: "nessa/open",
  ready: "nessa/ready",
  context: "nessa/app-context",
  command: "nessa/command",
  hostContext: "nessa/host-context",
} as const

export const pageTokensStyleId = "nessa-host-tokens"

/** Something in Nessa a page may point at. */
export type PageReference = ReferenceOpenParams

/** Where a page is shown, and the project Nessa made for its plugin. */
export interface PageContext {
  /** The view the plugin's manifest names. */
  readonly view: string
  readonly place: "sidebar" | "pane"
  /** Absent until the window has read the plugin's setup. */
  readonly projectId?: string
}

/** A command of the plugin's that the person picked on something in Nessa. */
export interface PageCommand {
  /** The command's id in the plugin's manifest. */
  readonly id: string
  readonly reference: PageReference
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
