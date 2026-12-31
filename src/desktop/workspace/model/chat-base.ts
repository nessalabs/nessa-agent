import type { FailureDiagnostic } from "./failure"

export interface ProjectBranches {
  readonly items: readonly string[]
  readonly current?: string
  readonly whole: boolean
}

export interface ChatBase {
  readonly branch?: string
  readonly ownCopy: true
}

export interface BaseChoice {
  readonly channelId: string
  readonly from?: string
  readonly byItself?: true
  readonly state: "open" | "asked" | "unsure"
}

export const longestAbout = 500

export function aboutOf(text: string): { readonly about?: string } {
  const about = text
    .trim()
    .slice(0, longestAbout)
    .replace(/[\uD800-\uDBFF]$/, "")
  return about === "" ? {} : { about }
}

const noWorktreesHere = "environment_not_configured"

const baseRefusals = [
  "not_a_repository",
  "branch_not_found",
  "folder_on_other_branch",
  "own_copy_not_made",
  noWorktreesHere,
]

export const refusesBase = (code: string | undefined): boolean =>
  code !== undefined && baseRefusals.includes(code)

const refusals: Readonly<Record<string, FailureDiagnostic>> = {
  not_a_repository: {
    code: "not_a_repository",
    message: "This project’s folder is not a Git repository. Choose Project folder.",
  },
  branch_not_found: {
    code: "branch_not_found",
    message: "That branch is no longer there. Choose another one.",
  },
  own_copy_not_made: {
    code: "own_copy_not_made",
    message:
      "The worktree could not be made. Check the disk’s free space, or choose Project folder.",
  },
  [noWorktreesHere]: {
    code: "own_worktree_not_offered",
    message: "This computer can’t give a chat its own worktree. Choose Project folder.",
  },
}

const earlierNotCleared: FailureDiagnostic = {
  code: "earlier_try_in_the_way",
  message: "What an earlier try left could not be cleared yet. Try again soon.",
}

export function baseDiagnostic(
  base: ChatBase | undefined,
  diagnostic: FailureDiagnostic | undefined,
): FailureDiagnostic | undefined {
  const code = diagnostic?.code
  if (base?.branch === undefined && code === "own_copy_not_made") return earlierNotCleared
  return base?.branch !== undefined && code !== undefined && Object.hasOwn(refusals, code)
    ? refusals[code]
    : diagnostic
}

export const baseOf = (choice: BaseChoice | undefined): ChatBase | undefined =>
  choice?.from !== undefined
    ? { branch: choice.from, ownCopy: true }
    : choice?.byItself
      ? { ownCopy: true }
      : undefined

export function baseAfterRestart(
  choice: BaseChoice | undefined,
  channelId: string | undefined,
  wasOnItsWay: boolean,
): BaseChoice | undefined {
  if (!wasOnItsWay && choice?.state !== "asked") return choice
  const held = choice ?? (channelId === undefined ? undefined : { channelId })
  return held && { ...held, state: "unsure" }
}
