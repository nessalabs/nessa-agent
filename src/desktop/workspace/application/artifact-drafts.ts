import {
  answerDraft,
  canCommit,
  commitSent,
  draftChanged,
  draftSaved,
  nextCommit,
  restoredDraft,
  sameDraftContent,
  settleDraft,
  startDraft,
  storedDraft,
  typeDraft,
  type DraftAnswer,
  type DraftState,
} from "../model/artifact-draft"
import {
  artifactHolder,
  artifactIdentity,
  ArtifactRefused,
  artifactTextOf,
  type ArtifactBase,
  type ArtifactCommitOutcome,
  type ArtifactKey,
} from "../model/artifacts"
import type {
  ArtifactDrafts,
  ArtifactDraftStore,
  ArtifactSource,
  WorkspaceHeldFiles,
} from "./ports"

export const artifactDraftInterval = 5 * 60_000

interface Held {
  draft: DraftState | undefined
  loaded: boolean
  loading: Promise<void> | undefined
  saving: Promise<void>
  savingCount: number
  committing: Promise<ArtifactCommitOutcome> | undefined
  landed: ArtifactBase | undefined
  cancelTimer: (() => void) | undefined
  readonly listeners: Set<() => void>
}

export function createArtifactDrafts({
  store,
  source,
  heldFiles,
  newRequestId,
  after,
}: {
  store: ArtifactDraftStore
  source: Pick<ArtifactSource, "revise" | "newest">
  heldFiles: WorkspaceHeldFiles
  newRequestId: () => string
  after: (ms: number, run: () => void) => () => void
}): ArtifactDrafts {
  const held = new Map<string, Held>()

  const entry = (key: ArtifactKey): Held => {
    const id = artifactIdentity(key)
    let found = held.get(id)
    if (!found) {
      found = {
        draft: undefined,
        loaded: false,
        loading: undefined,
        saving: Promise.resolve(),
        savingCount: 0,
        committing: undefined,
        landed: undefined,
        cancelTimer: undefined,
        listeners: new Set(),
      }
      held.set(id, found)
    }
    return found
  }

  const tell = (at: Held) => {
    for (const listener of at.listeners) listener()
  }

  const load = (key: ArtifactKey, at: Held) => {
    if (at.loaded || at.loading) return at.loading ?? Promise.resolve()
    at.loading = store
      .read(key)
      .then((stored) => {
        if (!at.draft && stored) at.draft = restoredDraft(stored)
      })
      .catch(() => undefined)
      .finally(() => {
        at.loaded = true
        at.loading = undefined
        arm(key, at)
        tell(at)
      })
    return at.loading
  }

  const persist = (key: ArtifactKey, at: Held) => {
    const draft = at.draft
    at.savingCount += 1
    at.saving = at.saving.then(async () => {
      let saved = true
      try {
        if (draft) await store.write(storedDraft(draft))
        else await store.remove(key)
      } catch {
        saved = false
      } finally {
        at.savingCount -= 1
      }
      const current = at.draft
      if (!current || !draft || (saved && !sameDraftContent(current, draft))) {
        prune(key, at)
        return
      }
      const next = draftSaved(current, saved)
      if (next !== current) {
        at.draft = next
        tell(at)
      }
      prune(key, at)
    })
  }

  const set = (key: ArtifactKey, at: Held, next: DraftState | undefined) => {
    if (next === at.draft) return
    at.draft = next
    persist(key, at)
    arm(key, at)
    tell(at)
  }

  const arm = (key: ArtifactKey, at: Held) => {
    const wanted = at.draft !== undefined && draftChanged(at.draft)
    if (!wanted) {
      at.cancelTimer?.()
      at.cancelTimer = undefined
      return
    }
    if (at.cancelTimer) return
    at.cancelTimer = after(artifactDraftInterval, () => {
      at.cancelTimer = undefined
      void commit(key, at).finally(() => arm(key, at))
    })
  }

  const answerOf = async (
    key: ArtifactKey,
    revision: Awaited<ReturnType<ArtifactSource["revise"]>>,
  ): Promise<DraftAnswer> => {
    switch (revision.kind) {
      case "committed":
        return { kind: "committed", version: revision.version }
      case "lost":
        return { kind: "lost" }
      case "refused":
        return revision.refusal === "version-cap"
          ? { kind: "cap" }
          : { kind: "refused", refusal: revision.refusal }
      case "stale": {
        try {
          const { version } = await source.newest(key)
          const blob = await heldFiles(
            artifactHolder(key),
            version,
            new AbortController().signal,
          )
          const text = artifactTextOf(await blob.arrayBuffer())
          return { kind: "stale", version: version.version, text }
        } catch (error) {
          return error instanceof ArtifactRefused
            ? { kind: "refused", refusal: error.refusal }
            : { kind: "lost" }
        }
      }
    }
  }

  const commit = (key: ArtifactKey, at: Held): Promise<ArtifactCommitOutcome> => {
    if (at.committing) return at.committing
    const draft = at.draft
    if (!draft || !canCommit(draft)) return Promise.resolve(heldBack(draft))
    const sent = nextCommit(draft, newRequestId)
    set(key, at, commitSent(draft, sent))
    const running = (async (): Promise<ArtifactCommitOutcome> => {
      let revision: Awaited<ReturnType<ArtifactSource["revise"]>>
      try {
        revision = await source.revise(key, sent)
      } catch {
        revision = { kind: "lost" }
      }
      const answer = await answerOf(key, revision)
      if (answer.kind === "committed")
        at.landed = { version: answer.version, mimeType: sent.mimeType, text: sent.text }
      const current = at.draft
      if (!current) return { kind: "unknown" }
      const next = answerDraft(current, answer)
      set(key, at, next)
      switch (answer.kind) {
        case "committed":
          return { kind: "committed", version: answer.version }
        case "stale":
          return next?.phase === "conflict" ? { kind: "conflict" } : { kind: "merged" }
        case "cap":
          return { kind: "refused", refusal: "version-cap" }
        case "refused":
          return { kind: "refused", refusal: answer.refusal }
        case "lost":
          return { kind: "unknown" }
      }
    })().finally(() => {
      at.committing = undefined
    })
    at.committing = running
    return running
  }

  const heldBack = (draft: DraftState | undefined): ArtifactCommitOutcome => {
    if (!draft || !draftChanged(draft)) return { kind: "unchanged" }
    if (draft.phase === "conflict") return { kind: "conflict" }
    if (draft.phase === "cap") return { kind: "refused", refusal: "version-cap" }
    return { kind: "unknown" }
  }

  const MAX_IDLE_LANDED = 16

  const isIdle = (at: Held) =>
    at.listeners.size === 0 &&
    at.draft === undefined &&
    at.loading === undefined &&
    at.savingCount === 0 &&
    at.committing === undefined &&
    at.cancelTimer === undefined

  const prune = (key: ArtifactKey, at: Held) => {
    const id = artifactIdentity(key)
    if (held.get(id) !== at || !isIdle(at)) return
    if (at.landed === undefined) {
      held.delete(id)
      return
    }
    let idleLanded = 0
    for (const [entryId, candidate] of held) {
      if (isIdle(candidate) && candidate.landed !== undefined) {
        idleLanded += 1
        if (idleLanded > MAX_IDLE_LANDED && entryId !== id) {
          held.delete(entryId)
        }
      }
    }
  }

  return {
    current(key) {
      return held.get(artifactIdentity(key))?.draft
    },
    loaded(key) {
      return held.get(artifactIdentity(key))?.loaded ?? false
    },
    follow(key, listener) {
      const at = entry(key)
      at.listeners.add(listener)
      void load(key, at).finally(() => prune(key, at))
      return () => {
        at.listeners.delete(listener)
        prune(key, at)
      }
    },
    edit(key, base, text) {
      const at = entry(key)
      const landed = at.landed && at.landed.version > base.version ? at.landed : base
      const draft =
        at.draft ?? (text === landed.text ? undefined : startDraft(key, landed))
      if (!draft) return
      set(key, at, typeDraft(draft, text))
    },
    settle(key, index, choice) {
      const at = entry(key)
      if (at.draft) set(key, at, settleDraft(at.draft, index, choice))
    },
    async commit(key) {
      const at = entry(key)
      await load(key, at)
      while (at.committing) await at.committing
      const result = await commit(key, at)
      prune(key, at)
      return result
    },
    async discard(key) {
      const at = entry(key)
      await load(key, at)
      if (at.committing) await at.committing
      set(key, at, undefined)
      await at.saving
      prune(key, at)
    },
  }
}
