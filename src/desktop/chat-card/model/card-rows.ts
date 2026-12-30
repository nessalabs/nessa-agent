import { pullPlace, type ChatFacts, type ChatPull } from "./chat-facts"

export type CheckMark =
  | { readonly kind: "failed" | "passed" | "running" }
  | { readonly kind: "counted"; readonly done: number; readonly total: number }

export interface LineCounts {
  readonly additions: number
  readonly deletions: number
}

export type CardRow =
  | {
      readonly kind: "code"
      readonly repository: string
      readonly branch: string | null
      readonly lines: LineCounts | null
    }
  | {
      readonly kind: "changed"
      readonly words: string
      readonly lines: LineCounts | null
    }
  | { readonly kind: "file"; readonly file: string; readonly name: string }
  | {
      readonly kind: "pull"
      readonly number: number
      readonly url: string
      readonly state: ChatPull["state"]
      readonly words: string
      readonly mark: CheckMark | null
    }
  | { readonly kind: "connect"; readonly gateway: string }

export interface MadeFile {
  readonly file: string
  readonly name: string
}

export const filesShown = 3

export function cardRows(
  facts: ChatFacts,
  { names, made }: { readonly names: boolean; readonly made: readonly MadeFile[] },
): readonly CardRow[] {
  const { code, pull } = facts
  if (code?.kind === "none")
    return made.slice(0, filesShown).map((file) => ({ kind: "file", ...file }))
  if (code === null) return []
  const { files, additions, deletions, whole } = code
  const lines = whole && files > 0 ? { additions, deletions } : null
  const rows: CardRow[] = []
  if (names)
    rows.push({ kind: "code", repository: code.name, branch: code.branch, lines })
  else if (files > 0 || !whole)
    rows.push({ kind: "changed", words: changedWords(files, whole), lines })
  if (pullPlace(code) === null || pull === null) return rows
  if (pull.kind === "signedOut") rows.push({ kind: "connect", gateway: facts.gateway })
  if (pull.kind === "found") rows.push(pullRow(pull.pull))
  return rows
}

function changedWords(files: number, whole: boolean): string {
  const words = files === 1 ? "1 file changed" : `${files} files changed`
  if (whole) return words
  return files > 0 ? `More than ${words}` : "Some files changed"
}

function pullRow(pull: ChatPull): CardRow {
  const { number, url, state } = pull
  return { kind: "pull", number, url, state, words: pullWords(pull), mark: markOf(pull) }
}

export function pullWords(pull: ChatPull): string {
  if (pull.state === "merged") return "Merged"
  if (pull.state === "closed") return "Closed"
  if (pull.state === "draft") return "Draft"
  if (pull.checks === "fail") {
    const failed = pull.runs.filter((run) => run.status === "fail")
    const only = failed.length === 1 ? failed[0] : undefined
    if (only) return `${only.name} failed`
    return failed.length > 1 ? `${failed.length} checks failed` : "Checks failed"
  }
  if (pull.mergeable === "conflicts") return "Has conflicts"
  if (pull.checks === "pending") return "Checks running"
  if (pull.review === "changes") return "Changes requested"
  if (pull.mergeable === "ready" && pull.checksComplete) return "Ready to merge"
  if (pull.review === "required") return "Waiting for review"
  return "Open"
}

function markOf(pull: ChatPull): CheckMark | null {
  if (pull.state === "merged" || pull.state === "closed") return null
  if (pull.checks === "fail") return { kind: "failed" }
  const total = pull.runs.length
  if (pull.checks === "pending") {
    if (!pull.checksComplete || total === 0) return { kind: "running" }
    const done = pull.runs.filter((run) => run.status !== "pending").length
    return { kind: "counted", done, total }
  }
  return pull.checksComplete && total > 0 ? { kind: "passed" } : null
}
