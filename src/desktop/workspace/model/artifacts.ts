export interface ArtifactKey {
  readonly sessionId: string
  readonly artifactId: string
}

export type ArtifactKind = "document" | "page" | "file"

export interface ArtifactAuthor {
  readonly kind: "person" | "agent"
  readonly person: string
  readonly personName?: string
  readonly executionId?: string
}

export interface ArtifactVersion {
  readonly artifactId: string
  readonly version: number
  readonly name: string
  readonly digest: string
  readonly mimeType: string
  readonly size: number
  readonly author: ArtifactAuthor
  readonly recordedAt: number
}

export interface ArtifactAnchor {
  readonly quote: string
  readonly prefix: string
  readonly suffix: string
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
  | {
      readonly kind: "version"
      readonly key: ArtifactKey
      readonly version: number
      readonly change: number
    }
  | { readonly kind: "comments"; readonly key: ArtifactKey; readonly change: number }
  | { readonly kind: "removed"; readonly key: ArtifactKey; readonly change: number }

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
  | "unavailable"

export interface ArtifactDraft {
  readonly key: ArtifactKey
  readonly baseVersion: number
  readonly text: string
  readonly kept: readonly string[]
  readonly savedHere: boolean
}

export type ArtifactCommitCause = "done" | "close" | "switch" | "interval"

export type ArtifactCommitOutcome =
  | { readonly kind: "committed"; readonly version: number }
  | { readonly kind: "unchanged" }
  | { readonly kind: "stale"; readonly newest: number }
  | { readonly kind: "refused"; readonly refusal: ArtifactRefusal }
  | { readonly kind: "unknown" }
