import { bytes } from "../../devices/model/devices"

export type HeldBy = "other_repository" | "git_at_work" | "hidden_changes" | "unreadable"

export type Removal = "done" | "not_kept" | "changed" | HeldBy
export type Restoral = "done" | "not_removed" | "no_project"

export interface Worktree {
  readonly chat: string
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
  unreadable: "Can’t be read whole",
}

export const removalWords = (outcome: Removal): string | undefined =>
  outcome === "done" || outcome === "not_kept"
    ? undefined
    : outcome === "changed"
      ? "It just changed. Try again."
      : `${heldWords[outcome]}.`

export const restoralWords = (outcome: Restoral): string | undefined =>
  outcome === "no_project" ? "Its project is gone." : undefined

export function grouped({ all }: Worktrees) {
  const removed = all
    .filter(({ stands }) => stands === "removed")
    .sort((one, other) => (other.removedAtMs ?? 0) - (one.removedAtMs ?? 0))
  return {
    used: all.filter(({ stands }) => stands === "used"),
    kept: all.filter(({ stands }) => stands === "kept"),
    removed: removed.slice(0, MOST_REMOVED_SHOWN),
    areMoreRemoved: removed.length > MOST_REMOVED_SHOWN,
  }
}

export function keptWords(contents: WorktreeContents | "unread" | undefined): string {
  if (contents === undefined || contents === "unread") return "Has unsaved work"
  const why = contents.heldBy ? heldWords[contents.heldBy] : "Has unsaved work"
  const size = contents.freesBytes === undefined ? undefined : bytes(contents.freesBytes)
  return [why, size].filter(Boolean).join(" · ")
}

export function usedWords(
  used: readonly Worktree[],
  contents: ReadonlyMap<string, WorktreeContents | "unread">,
): string {
  const known = used.map(({ chat }) => contents.get(chat))
  if (known.some((each) => each === undefined)) return String(used.length)
  const total = known.reduce<number>(
    (sum, each) =>
      sum + (each === undefined || each === "unread" ? 0 : (each.freesBytes ?? 0)),
    0,
  )
  return `${used.length} · ${bytes(total)}`
}

export function removedWords(atMs: number | undefined, language?: string): string {
  if (atMs === undefined) return "Removed"
  const day = new Intl.DateTimeFormat(language, { day: "numeric", month: "short" })
  return `Removed ${day.format(atMs)}`
}
