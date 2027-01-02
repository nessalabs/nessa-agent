import type { FilePart } from "./transcript"

export interface ArtifactKey {
  readonly gatewayId: string
  readonly artifactId: string
  readonly sessionId?: string
}

export function artifactIdentity({ gatewayId, artifactId }: ArtifactKey): string {
  return `${encodeURIComponent(gatewayId)}:${encodeURIComponent(artifactId)}`
}

export function sameArtifact(a: ArtifactKey, b: ArtifactKey): boolean {
  return a.gatewayId === b.gatewayId && a.artifactId === b.artifactId
}

const holderScheme = "artifact:"

export function artifactHolder(key: ArtifactKey): string {
  return `${holderScheme}${artifactIdentity(key)}:${encodeURIComponent(key.sessionId ?? "")}`
}

export function artifactHeldBy(holder: string): ArtifactKey | undefined {
  if (!holder.startsWith(holderScheme)) return undefined
  const [gatewayId = "", artifactId = "", sessionId = ""] = holder
    .slice(holderScheme.length)
    .split(":")
    .map(decodeURIComponent)
  return { gatewayId, artifactId, ...(sessionId ? { sessionId } : {}) }
}

export type ArtifactKind = "document" | "page" | "dashboard" | "investigation" | "file"

export interface ArtifactAuthor {
  readonly kind: "person" | "agent"
  readonly person: string
  readonly personName?: string
  readonly executionId?: string
  readonly app?: string
}

export interface ArtifactVersion {
  readonly artifactId: string
  readonly version: number
  readonly name: string
  readonly title?: string
  readonly digest: string
  readonly mediaType: string
  readonly size: number
  readonly author: ArtifactAuthor
  readonly recordedAt: number
  readonly commentId?: string
}

export function fileOfVersion({
  artifactId,
  version,
  name,
  title,
  digest,
  mediaType,
  size,
}: ArtifactVersion): FilePart {
  return {
    kind: "file",
    artifactId,
    version,
    name,
    ...(title === undefined ? {} : { title }),
    digest,
    mediaType,
    size,
  }
}

export interface ArtifactThreadEdit {
  readonly commentId: string
  readonly version: number
}

export function threadEditsOf(
  versions: readonly ArtifactVersion[],
): readonly ArtifactThreadEdit[] {
  return versions.flatMap((entry) =>
    entry.commentId ? [{ commentId: entry.commentId, version: entry.version }] : [],
  )
}

export interface ArtifactAnchor {
  readonly quote: string
  readonly prefix: string
  readonly suffix: string
  readonly startRelpos?: string
  readonly endRelpos?: string
}

export interface ArtifactReply {
  readonly replyId: string
  readonly author: ArtifactAuthor
  readonly text: string
  readonly createdAt: number
}

export interface ArtifactComment {
  readonly commentId: string
  readonly version: number
  readonly anchor?: ArtifactAnchor
  readonly outdated: boolean
  readonly author: ArtifactAuthor
  readonly text: string
  readonly createdAt: number
  readonly replies: readonly ArtifactReply[]
  readonly resolved: boolean
}

export type ArtifactChange =
  | { readonly kind: "changed"; readonly key: ArtifactKey; readonly change: number }
  | { readonly kind: "removed"; readonly key: ArtifactKey }

export type ArtifactRefusal =
  | "not-found"
  | "stale-version"
  | "replace-required"
  | "not-a-document"
  | "version-cap"
  | "quota"
  | "outputs-full"
  | "comment-target-gone"
  | "rate-limited"
  | "blank-text"
  | "text-too-long"
  | "text-not-allowed"
  | "quote-changed"
  | "quote-not-found"
  | "not-saved-yet"
  | "unavailable"

export interface ArtifactAnchorLimits {
  readonly quoteBytes: number
  readonly anchorContextCharacters: number
}

export interface ArtifactBase {
  readonly version: number
  readonly mimeType: string
  readonly text: string
}

const artifactTextDecoder = new TextDecoder("utf-8", { fatal: true })

export function artifactTextOf(bytes: ArrayBuffer): string {
  return artifactTextDecoder.decode(new Uint8Array(bytes))
}

export type ArtifactCommentAnswer =
  | { readonly commentId: string; readonly change: number }
  | { readonly refused: ArtifactRefusal }

export type ArtifactRevision =
  | { readonly kind: "committed"; readonly version: number; readonly change: number }
  | { readonly kind: "stale" }
  | { readonly kind: "lost" }
  | { readonly kind: "refused"; readonly refusal: ArtifactRefusal }

export type ArtifactCommitCause = "done" | "close" | "switch" | "interval"

export type ArtifactCommitOutcome =
  | { readonly kind: "committed"; readonly version: number }
  | { readonly kind: "unchanged" }
  | { readonly kind: "merged" }
  | { readonly kind: "conflict" }
  | { readonly kind: "refused"; readonly refusal: ArtifactRefusal }
  | { readonly kind: "unknown" }

export class ArtifactRefused extends Error {
  readonly refusal: ArtifactRefusal

  constructor(refusal: ArtifactRefusal) {
    super(`Artifact refused: ${refusal}`)
    this.refusal = refusal
    this.name = "ArtifactRefused"
  }
}

export function artifactKindOf(file: {
  readonly mediaType: string
  readonly name: string
}): ArtifactKind {
  const type = file.mediaType.split(";")[0]?.trim().toLowerCase()
  if (type === "text/markdown") return "document"
  if (type === "text/html" || type === "application/xhtml+xml") return "page"
  if (type === "application/vnd.nessa.dashboard+json") return "dashboard"
  if (type === "application/vnd.nessa.investigation+json") return "investigation"
  return "file"
}

export interface ArtifactAsk {
  readonly artifactId: string
  readonly version: number
  readonly quote?: string
  readonly commentId?: string
}

const extensions = /(\.(?:dashboard|investigation)\.json|\.[^.]+)$/i

export function artifactNameParts(name: string): {
  readonly stem: string
  readonly extension: string
} {
  const stem = name.replace(extensions, "")
  return stem === ""
    ? { stem: name, extension: "" }
    : { stem, extension: name.slice(stem.length) }
}

export type NameFault = "empty" | "character" | "long"

export type NameTyped =
  | { readonly name: string; readonly fault?: undefined }
  | { readonly name?: undefined; readonly fault: NameFault }

export function artifactNamed(
  typed: string,
  extension: string,
  mostBytes: number,
): NameTyped {
  const stem = typed.trim()
  const name = `${stem}${extension}`
  if (stem === "") return { fault: "empty" }
  if (/[/\p{Cc}]/u.test(stem)) return { fault: "character" }
  if (utf8.encode(name).byteLength > mostBytes) return { fault: "long" }
  return { name }
}

export function artifactTitleOf(file: {
  readonly name: string
  readonly title?: string
}): string {
  if (file.title !== undefined) return file.title
  return file.name
    .replace(extensions, "")
    .replace(/[-_]+/g, " ")
    .replace(/^./, (first) => first.toUpperCase())
}

const utf8 = new TextEncoder()

export function clipUtf8(text: string, bytes: number): string {
  let used = 0
  let end = 0
  for (const character of text) {
    used += utf8.encode(character).byteLength
    if (used > bytes) break
    end += character.length
  }
  return text.slice(0, end)
}

export interface CommentTextRules {
  readonly commentTextBytes: number
  readonly commentTextPattern: string
}

export function commentTextOf(
  raw: string,
  rules: CommentTextRules,
): { readonly text: string } | { readonly refused: ArtifactRefusal } {
  const text = raw.trim()
  if (!new RegExp(rules.commentTextPattern, "u").test(text))
    return { refused: text === "" ? "blank-text" : "text-not-allowed" }
  if (new TextEncoder().encode(text).length > rules.commentTextBytes)
    return { refused: "text-too-long" }
  return { text }
}
