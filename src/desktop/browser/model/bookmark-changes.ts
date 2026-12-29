import {
  bookmarkFor,
  expected,
  noBookmarks,
  type Bookmarks,
  type BookmarkStep,
} from "./bookmarks"

export interface WaitingChange {
  readonly id: string
  readonly steps: readonly BookmarkStep[]
  readonly answered: number | null
}

export interface BookmarkPicture {
  readonly revision: number
  readonly items: Bookmarks
}

export type HeldIds = ReadonlyMap<string, string>

export interface BookmarkChanges {
  readonly kept: BookmarkPicture | null
  readonly waiting: readonly WaitingChange[]
  readonly held: HeldIds
}

export const nothingKnown: BookmarkChanges = {
  kept: null,
  waiting: [],
  held: new Map(),
}

const unseen = (kept: BookmarkPicture | null, waiting: readonly WaitingChange[]) =>
  waiting.filter(
    ({ answered }) => answered === null || kept === null || answered > kept.revision,
  )

export function pictured(state: BookmarkChanges, kept: BookmarkPicture): BookmarkChanges {
  return { ...state, kept, waiting: unseen(kept, state.waiting) }
}

export function asked(
  state: BookmarkChanges,
  id: string,
  steps: readonly BookmarkStep[],
): BookmarkChanges {
  const named = steps.map((step) => renamed(step, (each) => knownId(state, each)))
  return { ...state, waiting: [...state.waiting, { id, steps: named, answered: null }] }
}

export function answered(
  state: BookmarkChanges,
  id: string,
  revision: number,
  told: HeldIds = new Map(),
): BookmarkChanges {
  const held = new Map([...state.held, ...told])
  const waiting = state.waiting.map((each) =>
    each.id === id
      ? { ...each, answered: revision }
      : {
          ...each,
          steps: each.steps.map((step) => renamed(step, (one) => held.get(one) ?? one)),
        },
  )
  return { ...state, held, waiting: unseen(state.kept, waiting) }
}

export function refused(state: BookmarkChanges, id: string): BookmarkChanges {
  return { ...state, waiting: state.waiting.filter((each) => each.id !== id) }
}

function renamed(step: BookmarkStep, known: (id: string) => string): BookmarkStep {
  const placed = (id: string | null) => (id === null ? null : known(id))
  switch (step.kind) {
    case "add":
      return { ...step, folder: placed(step.folder), before: placed(step.before) }
    case "move":
      return {
        ...step,
        id: known(step.id),
        folder: placed(step.folder),
        before: placed(step.before),
      }
    default:
      return { ...step, id: known(step.id) }
  }
}

export function knownId(state: BookmarkChanges, id: string): string {
  const held = state.held.get(id)
  if (held !== undefined) return held
  let items = state.kept?.items ?? noBookmarks
  for (const step of state.waiting.flatMap(({ steps }) => steps)) {
    if (step.kind === "add" && step.id === id)
      return (step.url !== null && bookmarkFor(items, step.url)?.id) || id
    items = expected(items, [step])
  }
  return id
}

export function shownBookmarks({ kept, waiting }: BookmarkChanges): Bookmarks {
  return waiting.reduce(
    (now, { steps }) => expected(now, steps),
    kept?.items ?? noBookmarks,
  )
}
