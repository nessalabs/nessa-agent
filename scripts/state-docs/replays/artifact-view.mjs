import { isDeepStrictEqual } from "node:util"
import {
  applyArtifactNews,
  nothingShown,
} from "../../../src/desktop/workspace/model/artifact-view.ts"

function versionOf(ver) {
  return {
    artifactId: "a1",
    version: ver,
    name: "plan.md",
    digest: `sha256:v${ver}`,
    mimeType: "text/markdown",
    size: 1,
    author: { kind: "agent", person: "" },
    recordedAt: 0,
  }
}

function commentsOf(notes) {
  return Array.from({ length: notes }, (_, index) => ({ commentId: `c${index + 1}` }))
}

function newsOf(message) {
  if (message.part === "gone") return { kind: "gone" }
  if (message.part === "version")
    return { kind: "version", change: message.s.seq, version: versionOf(message.s.ver) }
  return {
    kind: "comments",
    change: message.s.seq,
    comments: commentsOf(message.s.notes),
  }
}

function arrived(prev, next) {
  return prev.inbox.filter(
    (message) => !next.inbox.some((left) => isDeepStrictEqual(left, message)),
  )
}

function stepWith(apply) {
  return (prev, next, impl) => {
    if (!prev.open && next.open) return { action: "OpenView", state: nothingShown }
    if (prev.open && !next.open) return { action: "CloseView", state: impl }
    const gone = arrived(prev, next)
    if (gone.length === 1 && next.inbox.length < prev.inbox.length) {
      const message = gone[0]
      return { action: `Arrive:${message.part}`, state: apply(impl, newsOf(message)) }
    }
    if (next.asked !== prev.asked) return { action: "Ask", state: impl }
    if (!isDeepStrictEqual(prev.gw, next.gw)) return { action: "Change", state: impl }
    if (isDeepStrictEqual(prev, next)) return { action: "Unlink", state: impl }
    throw new Error(`Unmapped ArtifactView transition: ${JSON.stringify({ prev, next })}`)
  }
}

function brokenOneNumber(shown, news) {
  if (shown.gone || news.kind === "gone") return applyArtifactNews(shown, news)
  const newest = Math.max(shown.versionChange, shown.commentsChange)
  if (news.change <= newest) return shown
  return applyArtifactNews(shown, news)
}

export const artifactViewReplay = {
  id: "desktop-workspace-artifact-view",
  name: "ArtifactView",
  spec: "docs/state/tla/services/desktop/workspace/ArtifactView.tla",
  config: "docs/state/tla/services/desktop/workspace/ArtifactView.cfg",
  sources: ["src/desktop/workspace/model/artifact-view.ts"],
  defaultSeed: 42,
  init: () => nothingShown,
  step: stepWith(applyArtifactNews),
  observe: (impl) => ({
    vseq: impl.versionChange,
    ver: impl.version?.version ?? 0,
    cseq: impl.commentsChange,
    notes: impl.comments?.length ?? 0,
    gone: impl.gone,
  }),
  expect: (tla) => ({ ...tla.shown }),
  negativeControls: [
    {
      name: "one-change-number",
      description:
        "Compares every answer with the newest number of either part, so a comment list served before a newer version is dropped (breaks EachPartKeepsItsOwnOrder).",
      step: stepWith(brokenOneNumber),
    },
  ],
}
