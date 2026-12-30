import type { ChangesSource } from "../../application/ports"
import type { ChangeGuide, ChangedFile, ChangeListing } from "../../model/changes"
import {
  sampleChangedFiles,
  sampleChangeGuide,
  sampleChangeTexts,
  sampleManyFilesGuide,
} from "./sample-changes-data"

const root = "/Users/sam/code/nessa-agent"

function listingOf(files: readonly ChangedFile[], version: string): ChangeListing {
  return {
    state: "ready",
    version,
    root,
    repository: {
      name: "nessa-agent",
      github: "nessalabs/nessa-agent",
      branch: "claude/split-panes",
      baseRef: "main",
      baseCommit: "4b2e1d0",
    },
    files,
    totals: {
      files: files.length,
      additions: files.reduce((sum, file) => sum + file.additions, 0),
      deletions: files.reduce((sum, file) => sum + file.deletions, 0),
    },
    truncated: false,
  }
}

const changes: Readonly<Record<string, { listing: ChangeListing; guide?: ChangeGuide }>> =
  {
    "split-panes": {
      listing: listingOf(sampleChangedFiles.slice(0, 6), "sample-split-panes"),
      guide: sampleChangeGuide,
    },
    signing: {
      listing: listingOf(sampleChangedFiles, "sample-many-files"),
      guide: sampleManyFilesGuide,
    },
    "traffic-lights": {
      listing: listingOf(sampleChangedFiles.slice(0, 3), "sample-traffic-lights"),
    },
    "page-mode": {
      listing: listingOf(sampleChangedFiles.slice(1, 3), "sample-page-mode"),
    },
    tint: {
      listing: listingOf(sampleChangedFiles.slice(3, 4), "sample-tint"),
    },
  }

export function sampleChanges(): ChangesSource {
  return {
    async glance({ rawId }) {
      return changes[rawId]?.listing ?? { state: "notRepository" }
    },
    async read(sessionId) {
      return changes[sessionId]?.listing ?? { state: "notRepository" }
    },
    async file(_, __, file, side) {
      const texts = sampleChangeTexts[file.path]
      const text = side === "old" ? texts?.oldText : texts?.newText
      return typeof text === "string" ? { state: "ready", text } : { state: "binary" }
    },
    async guide(sessionId) {
      const held = changes[sessionId]
      if (!held || held.listing.state !== "ready") return null
      return { root, guide: held.guide ?? null, version: held.listing.version }
    },
  }
}
