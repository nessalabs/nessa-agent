import type { ArtifactComment, ArtifactThreadEdit, ArtifactVersion } from "./artifacts"

export interface ArtifactShown {
  readonly versionChange: number
  readonly named: boolean | undefined
  readonly version: ArtifactVersion | undefined
  readonly edits: readonly ArtifactThreadEdit[]
  readonly commentsChange: number
  readonly comments: readonly ArtifactComment[] | undefined
  readonly gone: boolean
}

export const nothingShown: ArtifactShown = {
  versionChange: 0,
  named: undefined,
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
      readonly named: boolean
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
        version: sameVersion(shown.version, news.version) ? shown.version : news.version,
        named: news.named,
        edits: news.edits,
      }
    case "comments":
      if (news.change <= shown.commentsChange) return shown
      return { ...shown, commentsChange: news.change, comments: news.comments }
    case "gone":
      return { ...shown, gone: true }
  }
}

function sameVersion(shown: ArtifactVersion | undefined, news: ArtifactVersion): boolean {
  return (
    shown !== undefined &&
    shown.artifactId === news.artifactId &&
    shown.version === news.version &&
    shown.name === news.name &&
    shown.title === news.title
  )
}

export function artifactReadsWanted(
  shown: ArtifactShown,
  change: number,
): { readonly version: boolean; readonly comments: boolean } {
  if (shown.gone) return { version: false, comments: false }
  return {
    version: change > shown.versionChange,
    comments: change > shown.commentsChange,
  }
}
