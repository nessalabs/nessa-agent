import type { ChangesSource } from "../../application/ports"
import type {
  ChangeGuide,
  ChangedFile,
  ChangeListing,
  OtherChanges,
  ReadyListing,
} from "../../model/changes"
import {
  sampleChangedFiles,
  sampleChangeGuide,
  sampleChangeTexts,
  sampleManyFilesGuide,
} from "./sample-changes-data"

const root = "/Users/sam/code/nessa-agent"

function listingOf(files: readonly ChangedFile[], version: string): ReadyListing {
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

const turnOf = (
  files: readonly ChangedFile[],
  version: string,
  others: OtherChanges["items"] = [],
): ReadyListing => ({
  ...listingOf(files, version),
  ...(others.length > 0 ? { others: { files: others.length, items: others } } : {}),
})

const turns: Readonly<Record<string, Readonly<Record<string, ReadyListing>>>> = {
  "traffic-lights": {
    "traffic-lights-1": turnOf(sampleChangedFiles.slice(1, 3), "sample-lights-1"),
    "traffic-lights-3": turnOf([], "sample-lights-none"),
    "traffic-lights-5": turnOf(sampleChangedFiles.slice(0, 1), "sample-lights-2"),
  },
  frost: {
    "frost-1": turnOf(sampleChangedFiles.slice(2, 4), "sample-frost", [
      {
        path: "src/desktop/workspace/ui/panes/split-panes.tsx",
        sessionId: "split-panes",
      },
      { path: "README.md" },
    ]),
  },
}

export function sampleChanges(): ChangesSource {
  return {
    async turns(sessionId) {
      const kept = Object.entries(turns[sessionId] ?? {})
      return {
        turns: kept.map(([turnId, listing]) => ({
          turnId,
          changed: listing.totals,
          others: listing.others?.files ?? 0,
          isWhole: !listing.truncated,
        })),
        isKeeping: false,
      }
    },
    async glance({ rawId }) {
      return changes[rawId]?.listing ?? { state: "notRepository" }
    },
    async read(sessionId, turnId) {
      if (turnId !== null) return turns[sessionId]?.[turnId] ?? { state: "turnNotKept" }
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
