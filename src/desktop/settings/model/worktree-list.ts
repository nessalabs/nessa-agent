import { bytes } from "../../devices/model/devices"

export type HeldBy = "other_repository" | "git_at_work" | "hidden_changes" | "not_whole"

export type Removal = "done" | "not_kept" | HeldBy
export type Restoral = "done" | "not_removed" | "no_project" | "folder_taken"

export interface Worktree {
  readonly sessionId: string
  readonly project: string
  readonly folder: string
  readonly stands: "used" | "kept" | "removed"
  readonly removedAtMs?: number
}

export interface WorktreeContents {
  readonly freesBytes?: number
  readonly heldBy?: HeldBy
}

export interface Worktrees {
  readonly all: readonly Worktree[]
  readonly areMore: boolean
}

export const MOST_REMOVED_SHOWN = 10

const heldWords: Record<HeldBy, string> = {
  other_repository: "Has another repository inside",
  git_at_work: "Git isn’t finished in it",
  hidden_changes: "Has changes Git was told to skip",
  not_whole: "Can’t be saved whole",
}

export const removalWords = (outcome: Removal): string | undefined =>
  outcome === "done" || outcome === "not_kept" ? undefined : `${heldWords[outcome]}.`

export const restoralWords = (outcome: Restoral): string | undefined =>
  outcome === "no_project"
    ? "Its project is gone."
    : outcome === "folder_taken"
      ? "Another folder is in its place."
      : undefined

export function grouped({ all }: Worktrees, areAllShown = false) {
  const removed = all
    .filter(({ stands }) => stands === "removed")
    .sort((one, other) => (other.removedAtMs ?? 0) - (one.removedAtMs ?? 0))
  return {
    used: all.filter(({ stands }) => stands === "used"),
    kept: all.filter(({ stands }) => stands === "kept"),
    removed: areAllShown ? removed : removed.slice(0, MOST_REMOVED_SHOWN),
    areMoreRemoved: !areAllShown && removed.length > MOST_REMOVED_SHOWN,
  }
}

const keptWhy = "Its chat was deleted"

export function keptWords(contents: WorktreeContents | "unread" | undefined): string {
  if (contents === undefined || contents === "unread") return keptWhy
  const why = contents.heldBy ? heldWords[contents.heldBy] : keptWhy
  const size = contents.freesBytes === undefined ? undefined : bytes(contents.freesBytes)
  return [why, size].filter(Boolean).join(" · ")
}

export function usedWords(
  used: readonly Worktree[],
  contents: ReadonlyMap<string, WorktreeContents | "unread">,
): string {
  const many = used.length === 1 ? "1 worktree" : `${used.length} worktrees`
  let total = 0
  for (const { sessionId } of used) {
    const known = contents.get(sessionId)
    if (known === undefined || known === "unread") return many
    total += known.freesBytes ?? 0
  }
  return `${many} · ${bytes(total)}`
}

export function removedWords(atMs: number | undefined, language?: string): string {
  if (atMs === undefined) return "Removed"
  const day = new Intl.DateTimeFormat(language, { day: "numeric", month: "short" })
  return `Removed ${day.format(atMs)}`
}
