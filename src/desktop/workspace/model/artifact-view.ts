import type {
  ArtifactChange,
  ArtifactComment,
  ArtifactThreadEdit,
  ArtifactVersion,
} from "./artifacts"

export interface ArtifactShown {
  readonly versionChange: number
  readonly version: ArtifactVersion | undefined
  readonly edits: readonly ArtifactThreadEdit[]
  readonly commentsChange: number
  readonly comments: readonly ArtifactComment[] | undefined
  readonly gone: boolean
}

export const nothingShown: ArtifactShown = {
  versionChange: 0,
  version: undefined,
  edits: [],
  commentsChange: 0,
  comments: undefined,
  gone: false,
}

export type ArtifactNews =
  | {
      readonly kind: "version"
      readonly change: number
      readonly version: ArtifactVersion
      readonly edits: readonly ArtifactThreadEdit[]
    }
  | {
      readonly kind: "comments"
      readonly change: number
      readonly comments: readonly ArtifactComment[]
    }
  | { readonly kind: "gone" }

export function applyArtifactNews(
  shown: ArtifactShown,
  news: ArtifactNews,
): ArtifactShown {
  if (shown.gone) return shown
  switch (news.kind) {
    case "version":
      if (news.change <= shown.versionChange) return shown
      return {
        ...shown,
        versionChange: news.change,
        version: news.version,
        edits: news.edits,
      }
    case "comments":
      if (news.change <= shown.commentsChange) return shown
      return { ...shown, commentsChange: news.change, comments: news.comments }
    case "gone":
      return { ...shown, gone: true }
  }
}

export function artifactReadsWanted(
  shown: ArtifactShown,
  announced: {
    readonly kind: Exclude<ArtifactChange["kind"], "removed">
    readonly change: number
  },
): { readonly version: boolean; readonly comments: boolean } {
  if (shown.gone) return { version: false, comments: false }
  return {
    version: announced.kind !== "comments" && announced.change > shown.versionChange,
    comments: announced.change > shown.commentsChange,
  }
}
