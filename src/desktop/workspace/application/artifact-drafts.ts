import {
  answerDraft,
  canCommit,
  commitSent,
  draftChanged,
  draftSaved,
  nextCommit,
  restoredDraft,
  settleDraft,
  startDraft,
  storedDraft,
  typeDraft,
  type DraftAnswer,
  type DraftState,
} from "../model/artifact-draft"
import type {
  ArtifactCommitOutcome,
  ArtifactKey,
} from "../model/artifacts"
import type { ArtifactDrafts, ArtifactDraftStore, ArtifactSource } from "./ports"

export const artifactDraftInterval = 5 * 60_000

interface Held {
  draft: DraftState | undefined
  loaded: boolean
  loading: Promise<void> | undefined
  saving: Promise<void>
  committing: Promise<ArtifactCommitOutcome> | undefined
  cancelTimer: (() => void) | undefined
  readonly listeners: Set<() => void>
}

const idOf = (key: ArtifactKey) => `${key.sessionId}\n${key.artifactId}`

export function createArtifactDrafts({
  store,
  source,
  newRequestId,
  after,
}: {
  store: ArtifactDraftStore
  source: Pick<ArtifactSource, "revise" | "newest" | "text">
  newRequestId: () => string
  after: (ms: number, run: () => void) => () => void
}): ArtifactDrafts {
  const held = new Map<string, Held>()

  const entry = (key: ArtifactKey): Held => {
    const id = idOf(key)
    let found = held.get(id)
    if (!found) {
      found = {
        draft: undefined,
        loaded: false,
        loading: undefined,
        saving: Promise.resolve(),
        committing: undefined,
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
    at.saving = at.saving.then(async () => {
      let saved = true
      try {
        if (draft) await store.write(storedDraft(draft))
        else await store.remove(key)
      } catch {
        saved = false
      }
      const current = at.draft
      if (!current || (saved && current !== draft)) return
      const next = draftSaved(current, saved)
      if (next === current) return
      at.draft = next
      tell(at)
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
          const text = await source.text(key, version)
          return { kind: "stale", version: version.version, text }
        } catch {
          return { kind: "lost" }
        }
      }
    }
  }

  const commit = (key: ArtifactKey, at: Held): Promise<ArtifactCommitOutcome> => {
    if (at.committing) return at.committing
    const draft = at.draft
    if (!draft || !canCommit(draft))
      return Promise.resolve(
        draft?.phase === "conflict" ? { kind: "conflict" } : { kind: "unchanged" },
      )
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

  return {
    current(key) {
      return held.get(idOf(key))?.draft
    },
    loaded(key) {
      return held.get(idOf(key))?.loaded ?? false
    },
    follow(key, listener) {
      const at = entry(key)
      at.listeners.add(listener)
      void load(key, at)
      return () => {
        at.listeners.delete(listener)
      }
    },
    edit(key, base, text) {
      const at = entry(key)
      const draft = at.draft ?? (text === base.text ? undefined : startDraft(key, base))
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
      return commit(key, at)
    },
    async discard(key) {
      const at = entry(key)
      await load(key, at)
      if (at.committing) await at.committing
      set(key, at, undefined)
      await at.saving
    },
  }
}
