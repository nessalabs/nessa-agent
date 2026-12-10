import {
  answerDraft,
  commitSent,
  nextCommit,
  settleDraft,
  startDraft,
  typeDraft,
} from "../../../src/desktop/workspace/model/artifact-draft.ts"
import { mergeConflicts } from "../../../src/desktop/workspace/model/artifact-merge.ts"

const key = { sessionId: "s1", artifactId: "a1" }
const BLOCKS = ["b1", "b2"]

function textOf(content) {
  return BLOCKS.map((block) => content[block])
    .filter((value) => value !== "del")
    .join("\n\n")
}

function phaseOf(draft) {
  if (!draft) return "none"
  if (draft.phase === "conflict" || draft.phase === "cap") return draft.phase
  return "editing"
}

function newest(impl) {
  return impl.versions.length
}

function openConflict(draft) {
  return draft.merge.chunks.findIndex(
    (chunk) => chunk.kind === "conflict" && !chunk.choice,
  )
}

function commit(impl, merge) {
  const draft = impl.draft
  const sent = nextCommit(draft, () => `r${impl.versions.length}`)
  const committing = commitSent(draft, sent)
  if (sent.baseVersion !== newest(impl)) {
    const version = newest(impl)
    const answer = { kind: "stale", version, text: impl.versions[version - 1].text }
    return { ...impl, draft: merge(committing, answer) }
  }
  if (newest(impl) >= impl.cap)
    return { ...impl, draft: answerDraft(committing, { kind: "cap" }) }
  const versions = [...impl.versions, { text: sent.text, replace: sent.replace }]
  return {
    ...impl,
    versions,
    draft: answerDraft(committing, { kind: "committed", version: versions.length }),
  }
}

function stepWith(merge) {
  return (prev, next, impl) => {
    if (next.vers.length > prev.vers.length && next.agent > prev.agent) {
      const content = next.vers[next.vers.length - 1].c
      return {
        action: "Publish",
        state: {
          ...impl,
          versions: [...impl.versions, { text: textOf(content), replace: false }],
        },
      }
    }
    if (next.ever.length > prev.ever.length) {
      const started =
        impl.draft ??
        startDraft(key, {
          version: newest(impl),
          mimeType: "text/markdown",
          text: impl.versions[newest(impl) - 1].text,
        })
      return {
        action: "Type",
        state: { ...impl, draft: typeDraft(started, textOf(next.mem.c)) },
      }
    }
    if (prev.dst === "conflict" && prev.conf.length > next.conf.length) {
      const [block] = prev.conf.filter((entry) => !next.conf.includes(entry))
      const choice = next.mem.kept.includes(block) ? "mine" : "theirs"
      return {
        action: `Settle:${choice}`,
        state: {
          ...impl,
          draft: settleDraft(impl.draft, openConflict(impl.draft), choice),
        },
      }
    }
    if (prev.dst === "editing") return { action: "Commit", state: commit(impl, merge) }
    throw new Error(
      `Unmapped ArtifactDraft transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenStaleLoadsNewest(draft, answer) {
  return {
    ...draft,
    baseVersion: answer.version,
    baseText: answer.text,
    text: answer.text,
    kept: [],
    merge: undefined,
    phase: "editing",
  }
}

export function artifactDraftReplayWith(cap) {
  return {
    id: "desktop-workspace-artifact-draft",
    name: "ArtifactDraft",
    spec: "docs/state/tla/services/desktop/workspace/ArtifactDraft.tla",
    config: "docs/state/tla/services/desktop/workspace/ArtifactDraft.cfg",
    sources: [
      "src/desktop/workspace/model/artifact-draft.ts",
      "src/desktop/workspace/model/artifact-merge.ts",
    ],
    defaultSeed: 42,
    init: () => ({
      cap,
      versions: [{ text: "x\n\ny", replace: false }],
      draft: undefined,
    }),
    step: stepWith(answerDraft),
    observe: (impl) => ({
      dst: phaseOf(impl.draft),
      text: impl.draft ? impl.draft.text : null,
      base: impl.draft ? impl.draft.baseVersion : 0,
      conflicts: impl.draft?.merge ? mergeConflicts(impl.draft.merge) : 0,
      versions: impl.versions.map((version) => version.text),
      replaced: impl.versions.map((version) => version.replace),
    }),
    expect: (tla) => ({
      dst: tla.dst,
      text: tla.dst === "none" ? null : textOf(tla.mem.c),
      base: tla.mem.base,
      conflicts: tla.conf.length,
      versions: tla.vers.map((version) => textOf(version.c)),
      replaced: tla.vers.map((version) => version.repl),
    }),
    negativeControls: [
      {
        name: "stale-loads-newest",
        description:
          "Loads the newest version over the draft on a stale answer, dropping what the person typed (breaks DraftNeverDroppedSilently).",
        step: stepWith(brokenStaleLoadsNewest),
      },
    ],
  }
}

export const artifactDraftReplay = artifactDraftReplayWith(4)
