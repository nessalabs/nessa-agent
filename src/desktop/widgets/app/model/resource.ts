import { appliedCsp, type AppliedCsp } from "./csp"
import { field, isObject, type Json, type JsonObject } from "./json-rpc"

export const appMimeType = "text/html;profile=mcp-app"

export interface AppPermissions {
  readonly microphone: boolean
}

export interface UiResource {
  readonly html: string
  readonly csp: AppliedCsp
  readonly permissions: AppPermissions
}

function asked(permissions: Json | undefined, name: string): boolean {
  if (!isObject(permissions)) return false
  const value = field(permissions, name)
  return value === true || isObject(value)
}

export function frameAllow(permissions: AppPermissions): string {
  return permissions.microphone ? "microphone *" : ""
}

function decodeBase64(blob: string): string | undefined {
  try {
    const binary = atob(blob)
    const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0))
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
  } catch {
    return undefined
  }
}

export function uiResource(result: JsonObject, uri: string): UiResource | undefined {
  const contents = field(result, "contents")
  if (!Array.isArray(contents)) return undefined
  const item = (contents as readonly Json[]).find(
    (entry): entry is JsonObject => isObject(entry) && field(entry, "uri") === uri,
  )
  if (!item || field(item, "mimeType") !== appMimeType) return undefined
  const text = field(item, "text")
  const blob = field(item, "blob")
  const html =
    typeof text === "string" && blob === undefined
      ? text
      : typeof blob === "string" && text === undefined
        ? decodeBase64(blob)
        : undefined
  if (html === undefined || html.trim() === "") return undefined
  const meta = field(item, "_meta")
  const ui = isObject(meta) ? field(meta, "ui") : undefined
  return {
    html,
    csp: appliedCsp(ui),
    permissions: {
      microphone: asked(
        isObject(ui) ? field(ui, "permissions") : undefined,
        "microphone",
      ),
    },
  }
}
