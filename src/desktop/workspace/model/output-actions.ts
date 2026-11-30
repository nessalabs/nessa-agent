import type { FilePart } from "./transcript"

export type OutputAction = "openWindow" | "pin" | "installApp" | "refresh" | "delete"

export interface OutputHost {
  readonly openWindow: boolean
  readonly installApp: boolean
  readonly pin: boolean
  readonly delete: boolean
}

export const INSTALL_PAGE_MAX_BYTES = 44 * 1024

const HTML_TYPES = new Set(["text/html", "application/xhtml+xml"])

export function installablePage(
  file: Pick<FilePart, "name" | "mimeType" | "size">,
): boolean {
  const extension = extensionOf(file.name)
  return (
    (extension === "html" || extension === "htm") &&
    HTML_TYPES.has(baseType(file.mimeType)) &&
    file.size > 0 &&
    file.size <= INSTALL_PAGE_MAX_BYTES
  )
}

export function outputActions(
  file: Pick<FilePart, "name" | "mimeType" | "size"> | undefined,
  host: OutputHost,
): readonly (readonly OutputAction[])[] {
  const first: OutputAction[] = []
  if (file && host.openWindow) first.push("openWindow")
  if (file && host.pin) first.push("pin")
  if (file && host.installApp && installablePage(file)) first.push("installApp")
  const groups: OutputAction[][] = [
    first,
    ["refresh"],
    file && host.delete ? ["delete"] : [],
  ]
  return groups.filter((group) => group.length > 0)
}

const APP_ID_MAX = 64

export function appIdFor(name: string): string {
  const dot = name.lastIndexOf(".")
  const stem = dot > 0 ? name.slice(0, dot) : name
  const slug = stem
    .normalize("NFKD")
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "-")
    .replace(/-+/g, "-")
    .replace(/^[-_]+|[-_]+$/g, "")
    .slice(0, APP_ID_MAX)
    .replace(/[-_]+$/g, "")
  if (slug === "" || slug === "nessa") return `page-${slug || "app"}`.slice(0, APP_ID_MAX)
  return slug
}

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".")
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ""
}

function baseType(mimeType: string): string {
  return mimeType.split(";")[0].trim().toLowerCase()
}
