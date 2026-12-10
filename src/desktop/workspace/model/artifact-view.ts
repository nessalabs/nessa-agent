import type { ArtifactComment, ArtifactVersion } from "./artifacts"

export interface ArtifactShown {
  readonly versionChange: number
  readonly version: ArtifactVersion | undefined
  readonly commentsChange: number
  readonly comments: readonly ArtifactComment[] | undefined
  readonly gone: boolean
}

export const nothingShown: ArtifactShown = {
  versionChange: 0,
  version: undefined,
  commentsChange: 0,
  comments: undefined,
  gone: false,
}

export type ArtifactNews =
  | {
      readonly kind: "version"
      readonly change: number
      readonly version: ArtifactVersion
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
      return { ...shown, versionChange: news.change, version: news.version }
    case "comments":
      if (news.change <= shown.commentsChange) return shown
      return { ...shown, commentsChange: news.change, comments: news.comments }
    case "gone":
      return { ...shown, gone: true }
  }
}

export function artifactNewsWanted(
  shown: ArtifactShown,
  announced: { readonly kind: "version" | "comments"; readonly change: number },
): boolean {
  if (shown.gone) return false
  return announced.kind === "version"
    ? announced.change > shown.versionChange
    : announced.change > shown.commentsChange
}
