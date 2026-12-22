import type { ArtifactBase, ArtifactKey, ArtifactRefusal } from "./artifacts"
import {
  mergeArtifact,
  mergeConflicts,
  mergedText,
  settleConflict,
  type ArtifactMerge,
  type KeptBlocks,
} from "./artifact-merge.ts"

export type DraftPhase = "editing" | "conflict" | "committing" | "failed" | "cap"

export interface SentCommit {
  readonly requestId: string
  readonly baseVersion: number
  readonly mimeType: string
  readonly text: string
  readonly replace: boolean
}

export interface DraftState {
  readonly key: ArtifactKey
  readonly mimeType: string
  readonly baseVersion: number
  readonly baseText: string
  readonly text: string
  readonly kept: readonly KeptBlocks[]
  readonly merge: ArtifactMerge | undefined
  readonly phase: DraftPhase
  readonly sent: SentCommit | undefined
  readonly refusal: ArtifactRefusal | undefined
  readonly unsaved: boolean
}

export type DraftAnswer =
  | { readonly kind: "committed"; readonly version: number }
  | { readonly kind: "stale"; readonly version: number; readonly text: string }
  | { readonly kind: "cap" }
  | { readonly kind: "lost" }
  | { readonly kind: "refused"; readonly refusal: ArtifactRefusal }

export function startDraft(key: ArtifactKey, base: ArtifactBase): DraftState {
  return {
    key,
    mimeType: base.mimeType,
    baseVersion: base.version,
    baseText: base.text,
    text: base.text,
    kept: [],
    merge: undefined,
    phase: "editing",
    sent: undefined,
    refusal: undefined,
    unsaved: false,
  }
}

export function draftBase(draft: DraftState): ArtifactBase {
  return {
    version: draft.baseVersion,
    mimeType: draft.mimeType,
    text: draft.baseText,
  }
}

export function draftChanged(draft: DraftState): boolean {
  return draft.text !== draft.baseText
}

export function typeDraft(draft: DraftState, text: string): DraftState {
  if (draft.phase === "conflict" || draft.text === text) return draft
  return { ...draft, text }
}

export function canCommit(draft: DraftState): boolean {
  return (draft.phase === "editing" || draft.phase === "failed") && draftChanged(draft)
}

export function nextCommit(draft: DraftState, newRequestId: () => string): SentCommit {
  const replace = draft.kept.length > 0
  const sent = draft.sent
  const same =
    draft.phase === "failed" &&
    sent !== undefined &&
    sent.text === draft.text &&
    sent.baseVersion === draft.baseVersion &&
    sent.mimeType === draft.mimeType &&
    sent.replace === replace
  return same
    ? sent
    : {
        requestId: newRequestId(),
        baseVersion: draft.baseVersion,
        mimeType: draft.mimeType,
        text: draft.text,
        replace,
      }
}

export function commitSent(draft: DraftState, sent: SentCommit): DraftState {
  return { ...draft, phase: "committing", sent, refusal: undefined }
}

export function answerDraft(
  draft: DraftState,
  answer: DraftAnswer,
): DraftState | undefined {
  if (draft.phase !== "committing" || !draft.sent) return draft
  const sent = draft.sent
  switch (answer.kind) {
    case "committed":
      if (draft.text === sent.text) return undefined
      return {
        ...draft,
        baseVersion: answer.version,
        baseText: sent.text,
        kept: [],
        phase: "editing",
      }
    case "stale": {
      const merge = mergeArtifact(draft.baseText, draft.text, answer.text, draft.kept)
      const open = mergeConflicts(merge) > 0
      return {
        ...draft,
        baseVersion: answer.version,
        baseText: answer.text,
        text: mergedText(merge),
        kept: merge.kept,
        merge: open ? merge : undefined,
        phase: open ? "conflict" : "editing",
      }
    }
    case "cap":
      return { ...draft, phase: "cap", refusal: "version-cap" }
    case "lost":
      return { ...draft, phase: "failed" }
    case "refused":
      return { ...draft, phase: "failed", refusal: answer.refusal }
  }
}

export function settleDraft(
  draft: DraftState,
  index: number,
  choice: "mine" | "theirs",
): DraftState {
  if (draft.phase !== "conflict" || !draft.merge) return draft
  const merge = settleConflict(draft.merge, index, choice)
  const open = mergeConflicts(merge) > 0
  return {
    ...draft,
    text: mergedText(merge),
    kept: merge.kept,
    merge: open ? merge : undefined,
    phase: open ? "conflict" : "editing",
  }
}

export function sameDraftContent(one: DraftState, other: DraftState): boolean {
  return (Object.keys(one) as (keyof DraftState)[]).every(
    (field) => field === "unsaved" || one[field] === other[field],
  )
}

export function draftSaved(draft: DraftState, saved: boolean): DraftState {
  return draft.unsaved === !saved ? draft : { ...draft, unsaved: !saved }
}

export type StoredDraft = Omit<DraftState, "phase" | "unsaved"> & {
  readonly phase: Exclude<DraftPhase, "committing">
}

export function storedDraft(draft: DraftState): StoredDraft {
  const { unsaved: _unsaved, ...rest } = draft
  return { ...rest, phase: draft.phase === "committing" ? "failed" : draft.phase }
}

export function restoredDraft(stored: StoredDraft): DraftState {
  return { ...stored, unsaved: false }
}
