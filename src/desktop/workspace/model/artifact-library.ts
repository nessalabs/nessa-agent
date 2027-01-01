export const libraryKinds = [
  "document",
  "page",
  "dashboard",
  "investigation",
  "text",
  "word",
  "spreadsheet",
  "slides",
  "pdf",
  "image",
  "video",
  "audio",
  "code",
  "data",
  "archive",
  "other",
] as const

export type LibraryKind = (typeof libraryKinds)[number]

export function libraryKindOf(wire: string): LibraryKind {
  return libraryKinds.find((kind) => kind === wire) ?? "other"
}

export type LibraryReach = "own" | "group" | "share"

export interface LibraryWireRow {
  readonly conversationId?: string
  readonly artifactId: string
  readonly name: string
  readonly title?: string
  readonly mediaType: string
  readonly kind: LibraryKind
  readonly size: number
  readonly version: number
  readonly digest: string
  readonly recordedAtMs: number
  readonly revision: number
  readonly publisher: "person" | "agent"
  readonly app?: string
  readonly reach: LibraryReach
  readonly channelId?: string
  readonly folderId?: string
  readonly chatTitle?: string
  readonly openedAt?: number
  readonly recentAt?: number
}

export type LibrarySort = "newest" | "recent"

export interface LibraryCursor {
  readonly incarnation: string
  readonly seq: number
  readonly at?: number
}

export interface LibraryAsk {
  readonly sort: LibrarySort
  readonly limit: number
  readonly cursor?: LibraryCursor
  readonly channelId?: string
  readonly folderId?: string
  readonly reach?: LibraryReach
  readonly kind?: LibraryKind
  readonly app?: string
  readonly query?: string
}

export interface LibraryPage {
  readonly rows: readonly LibraryWireRow[]
  readonly next?: LibraryCursor
  readonly whole: boolean
  readonly kinds?: readonly LibraryKind[]
  readonly apps?: readonly string[]
}

export type LibraryRefusal = "unavailable" | "not_allowed" | "stale-cursor" | "failed"

export class LibraryRefused extends Error {
  readonly refusal: LibraryRefusal

  constructor(refusal: LibraryRefusal, options?: ErrorOptions) {
    super(refusal, options)
    this.refusal = refusal
    this.name = "LibraryRefused"
  }
}
