import type { StandingTurn } from "../../model/changed-turns"
import {
  isAdded,
  type ChatWork,
  type WorkObstacle,
  type WorkRefusal,
  type WorkState,
} from "../../model/chat-work"

const unfinished = "A merge or rebase isn’t finished in"

const words: Record<WorkObstacle, (into: string) => string> = {
  conflict: (into) => `The same lines were changed on ${into}`,
  "open-edits": () => "Files with open edits are in the way",
  "other-repository": () => "This chat’s worktree holds another repository",
  "worktree-unfinished": () => `${unfinished} this chat’s worktree`,
  "worktree-unreadable": () => "Part of this chat’s worktree can’t be read",
  "worktree-on-other-branch": () => "This chat’s worktree is on another branch",
  "branch-gone": (into) => `The branch ${into} is gone`,
  "branch-in-use": (into) => `${into} is taken by another worktree`,
  "branch-moving": (into) => `${into} keeps changing. Try again`,
  "project-unfinished": () => `${unfinished} your project folder`,
  "being-set-up": () => "The project is still being set up",
  "at-work": () => "An agent is still working here",
  "not-taken": () => "This didn’t work. Nothing changed",
  unread: () => "Couldn’t check where this stands",
  unconfirmed: () => "Nessa couldn’t confirm this just now",
}

export const combiningWords = (into: string): string => words.conflict(into)

export const unsolvedWords = "Both versions are still in these files"

export const refusalWords = (refusal: WorkRefusal, into: string): string =>
  words[refusal.why](into)

const shownFiles = 3

export function filesInTheWay({ files, more }: Pick<WorkRefusal, "files" | "more">) {
  const shown = files.slice(0, shownFiles)
  const left = files.length - shown.length
  return {
    shown,
    rest: left > 0 ? `${left}${more ? "+" : ""} more` : more ? "and more" : null,
  }
}

export function standing(state: WorkState, files: number | null): string {
  if (isAdded(state)) return "Nothing left to merge"
  if (files === null) return ""
  if (files === 0)
    return state.work?.canAdd ? `Not in ${state.work.into} yet` : "Nothing to merge"
  return changedWords(files)
}

export const filesWords = (files: number): string =>
  files === 1 ? "1 file" : `${files} files`

export const changedWords = (files: number): string => `${filesWords(files)} changed`

export function besideTheCount({ turn, isEarlier }: StandingTurn): string | null {
  if (turn.others > 0) return turn.others === 1 ? "1 other" : `${turn.others} others`
  return isEarlier ? "earlier turn" : null
}

export function mergeWords(isMerging: boolean, work: ChatWork): string {
  if (isMerging) return "Merging…"
  if (work.combining) return "Combining…"
  return work.unsolved.length > 0 ? "Combine again" : `Merge into ${work.into}`
}
