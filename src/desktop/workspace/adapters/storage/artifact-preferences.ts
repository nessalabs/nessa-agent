import { storedPreference } from "../../../adapters/stored-preference"

export type ArtifactPageWidth = "standard" | "wide"

export const artifactCommentsWidths = { min: 280, first: 320 } as const

export const artifactPageWidth = storedPreference<ArtifactPageWidth>({
  key: "nessa.desktop.artifacts.page-width",
  event: "nessa:artifact-page-width",
  parse: (stored) => (stored === "wide" ? "wide" : "standard"),
})

export const artifactCommentsWidth = storedPreference<number>({
  key: "nessa.desktop.artifacts.comments-width",
  event: "nessa:artifact-comments-width",
  parse: (stored) => {
    const width = typeof stored === "string" ? Number.parseInt(stored, 10) : NaN
    return Number.isFinite(width) && width >= artifactCommentsWidths.min
      ? width
      : artifactCommentsWidths.first
  },
})
