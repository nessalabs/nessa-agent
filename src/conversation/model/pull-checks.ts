export type PullAsk = { readonly repository: string; readonly number: number }

export type CheckRun = {
  readonly name: string
  readonly status: "pass" | "fail" | "pending"
  readonly detail: string
}

export type PullFacts = {
  readonly title: string
  readonly state: "open" | "draft" | "merged" | "closed"
  readonly checks: CheckRun["status"]
  readonly runs: readonly CheckRun[]
  readonly everyCheckTold: boolean
}

export type PullTrouble = "signedOut" | "locked" | "missing" | "refused" | "unreachable"

export type PullRead =
  | { readonly kind: "read"; readonly pull: PullFacts }
  | { readonly kind: "notTheirs" }
  | { readonly kind: "trouble"; readonly why: PullTrouble }

export const pullFreshMs = { settled: 60_000, moving: 15_000 } as const

export type ChecksSaid =
  | {
      readonly look: "counting"
      readonly passed: number
      readonly failed: number
      readonly total: number
      readonly now: string
    }
  | {
      readonly look: "running" | "passed" | "failed" | "merged" | "quiet"
      readonly words: string
    }

const counted = (total: number, what: string) =>
  `${total} ${total === 1 ? "check" : "checks"} ${what}`

export function checksSaid({
  state,
  checks,
  runs,
  everyCheckTold,
}: PullFacts): ChecksSaid {
  if (state === "merged") return { look: "merged", words: "Merged" }
  if (state === "closed") return { look: "quiet", words: "Closed" }
  if (everyCheckTold && runs.length === 0)
    return { look: "quiet", words: "No checks yet" }
  const pending = runs.filter(({ status }) => status === "pending")
  const failed = runs.filter(({ status }) => status === "fail").length
  const [next] = pending
  if (next && !everyCheckTold) return { look: "running", words: "Checks are running" }
  if (next)
    return {
      look: "counting",
      passed: runs.length - pending.length - failed,
      failed,
      total: runs.length,
      now: (pending.find(({ detail }) => detail === "Running") ?? next).name,
    }
  if (checks === "fail")
    return {
      look: "failed",
      words: everyCheckTold
        ? `${failed} of ${counted(runs.length, "failed")}`
        : "Some checks failed",
    }
  if (checks === "pass")
    return {
      look: "passed",
      words: !everyCheckTold
        ? "All checks passed"
        : runs.length === 1
          ? "1 check passed"
          : `All ${counted(runs.length, "passed")}`,
    }
  return { look: "quiet", words: "Not every check could be read" }
}

export function readAgainMs(read: PullRead): number | undefined {
  if (read.kind === "notTheirs") return undefined
  if (read.kind === "trouble") return pullFreshMs.settled
  const { look } = checksSaid(read.pull)
  if (look === "merged") return undefined
  return look === "counting" || look === "running"
    ? pullFreshMs.moving
    : pullFreshMs.settled
}

export const troubleSaid: Readonly<Record<PullTrouble, string>> = {
  signedOut: "Connect GitHub in Settings",
  locked: "Unlock the vault first",
  missing: "Not found on GitHub",
  refused: "GitHub doesn’t show it to you",
  unreachable: "GitHub can’t be reached right now",
}

export const pullAddress = ({ repository, number }: PullAsk): string =>
  `https://github.com/${repository}/pull/${number}`
