import type {
  GithubCheck,
  GithubPull,
  GithubRead,
  GithubRoll,
  GithubSheet,
} from "./github-sheet"

export type GithubRollShown = GithubRoll

const rollWords: Readonly<Record<GithubRollShown, string>> = {
  merged: "Merged",
  failed: "A check failed",
  passed: "Checks pass",
  running: "Checks running",
  noChecks: "No checks yet",
}

const stateWords: Readonly<Record<GithubPull["state"], string>> = {
  open: "Open",
  draft: "Draft",
  merged: "Merged",
  closed: "Closed",
}

export function rollWord(roll: GithubRollShown): string {
  return rollWords[roll]
}

export function shortReference(reference: string): string {
  return reference.replace(/^[^/]*\//, "")
}

export function numberOf(reference: string): string {
  return reference.replace(/^.*#/, "#")
}

export function githubUrl(reference: string, kind: "pull" | "issues"): string | null {
  const match = /^([\w.-]+)\/([\w.-]+)#(\d+)$/.exec(reference)
  if (!match) return null
  return `https://github.com/${match[1]}/${match[2]}/${kind}/${match[3]}`
}

export function pullMeta(pull: GithubPull): string {
  const commits = `${pull.commits} commit${pull.commits === 1 ? "" : "s"}`
  return [shortReference(pull.reference), stateWords[pull.state], commits].join(" · ")
}

export function checksDone(pull: GithubPull): number {
  return pull.checks.filter(
    (check) => check.state === "passed" || check.state === "skipped",
  ).length
}

function names(reviewers: readonly string[]): string {
  if (reviewers.length <= 1) return reviewers[0] ?? "Someone"
  return `${reviewers[0]} and ${reviewers.length - 1} more`
}

function reviewWords(pull: GithubPull): string | null {
  switch (pull.review) {
    case "approved":
      return `${names(pull.reviewers)} approved`
    case "changesRequested":
      return `${names(pull.reviewers)} asked for changes`
    case "commented":
      return `${names(pull.reviewers)} reviewed`
    case "none":
      return "Waiting for review"
    case "unknown":
      return null
  }
}

export function pullFooter(pull: GithubPull): string {
  if (pull.state === "merged") {
    const by = pull.mergedBy ? `Merged by ${pull.mergedBy}` : "Merged"
    return pull.review === "none" || pull.review === "unknown" ? by : `${by} after review`
  }
  if (pull.state === "closed") return "Closed without merging"
  const review = reviewWords(pull)
  const parts = review === null ? [] : [review]
  if (pull.conflicts === false) parts.push(`No conflicts with ${pull.base}`)
  if (pull.conflicts === true) parts.push(`Conflicts with ${pull.base}`)
  return parts.join(" · ")
}

export function checkTime(check: GithubCheck): string {
  if (check.state === "running") return "running"
  if (check.state === "queued") return "queued"
  if (check.seconds === undefined) return check.state === "skipped" ? "skipped" : ""
  const minutes = Math.floor(check.seconds / 60)
  return `${minutes}m ${String(check.seconds % 60).padStart(2, "0")}s`
}

function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`
}

export function sheetCount(read: GithubRead): string {
  return `${plural(read.pullRequests.length, "pull request")}, ${plural(read.issues.length, "issue")}`
}

export interface GithubChipShown {
  readonly number: string
  readonly roll: GithubRollShown | null
  readonly more: number
}

export function chipShown(
  links: readonly string[],
  read: GithubRead | null,
  mirrorOf?: string,
): GithubChipShown | null {
  const counted = (reference: string) => reference !== mirrorOf
  const first = read?.pullRequests[0]
  if (read && first) {
    return {
      number: numberOf(first.reference),
      roll: first.roll,
      more:
        read.pullRequests.length -
        1 +
        read.issues.filter((issue) => counted(issue.reference)).length,
    }
  }
  const link = links[0]
  if (link === undefined) return null
  return {
    number: numberOf(link),
    roll: null,
    more: links.slice(1).filter(counted).length,
  }
}

export function ageWords(at: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - at) / 60_000)
  if (minutes < 1) return "just now"
  if (minutes < 60) return `${minutes}m ago`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}

const refusalWords: Readonly<Record<string, string>> = {
  issue_source_not_connected: "GitHub is not connected on this gateway.",
  issue_source_unauthorized: "GitHub refused the sign-in. Connect it again.",
  not_allowed: "You can't read GitHub for this task.",
  issue_not_found: "This task is gone.",
}

export interface SheetNote {
  readonly words: string
  readonly retry: boolean
  readonly connect: boolean
}

export function sheetNote(sheet: GithubSheet, now: number): SheetNote | null {
  switch (sheet.phase) {
    case "idle":
    case "fresh":
    case "revalidating":
      return null
    case "loading":
      return { words: "Reading GitHub…", retry: false, connect: false }
    case "rateLimited":
      return {
        words: "GitHub asked to wait a minute. It tries again by itself.",
        retry: false,
        connect: false,
      }
    case "failed":
      return { words: "Could not reach GitHub.", retry: true, connect: false }
    case "refused": {
      const code = sheet.refusal ?? ""
      return {
        words: Object.hasOwn(refusalWords, code)
          ? (refusalWords[code] as string)
          : "GitHub could not be read.",
        retry: false,
        connect:
          code === "issue_source_not_connected" || code === "issue_source_unauthorized",
      }
    }
    case "stale": {
      const at = sheet.read ? ageWords(sheet.read.readAtMs, now) : ""
      const limited =
        sheet.refusal === "issue_source_rate_limited" ||
        sheet.read?.retryAtMs !== undefined
      return {
        words: limited
          ? `From GitHub ${at}. GitHub asked to wait, so this is not current.`
          : `From GitHub ${at}. GitHub could not be reached since.`,
        retry: !limited,
        connect: false,
      }
    }
  }
}
