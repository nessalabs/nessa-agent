import type { IssueGithubPull, IssueReadGithubResult } from "@nessa/client"

export type GithubSheetPhase =
  | "idle"
  | "loading"
  | "fresh"
  | "stale"
  | "revalidating"
  | "rateLimited"
  | "refused"
  | "failed"

export interface GithubSheetTarget {
  readonly project: string
  readonly issueId: string
}

export interface GithubSheet {
  readonly target: GithubSheetTarget | null
  readonly phase: GithubSheetPhase
  readonly seq: number
  readonly inflight: boolean
  readonly again: boolean
  readonly read: IssueReadGithubResult | null
  readonly refusal: string | null
}

export const closedSheet: GithubSheet = {
  target: null,
  phase: "idle",
  seq: 0,
  inflight: false,
  again: false,
  read: null,
  refusal: null,
}

export type GithubSheetEvent =
  | { readonly kind: "opened"; readonly target: GithubSheetTarget }
  | { readonly kind: "closed" }
  | { readonly kind: "asked"; readonly seq: number }
  | {
      readonly kind: "answered"
      readonly seq: number
      readonly read: IssueReadGithubResult
    }
  | { readonly kind: "refused"; readonly seq: number; readonly code: string }
  | { readonly kind: "changed"; readonly target: GithubSheetTarget }

const dropsData = new Set([
  "issue_source_not_connected",
  "issue_source_unauthorized",
  "issue_not_permitted",
  "issue_not_found",
])

const sameTarget = (a: GithubSheetTarget | null, b: GithubSheetTarget) =>
  a !== null && a.project === b.project && a.issueId === b.issueId

function shown(read: IssueReadGithubResult): GithubSheetPhase {
  return read.fresh && read.retryAt === undefined ? "fresh" : "stale"
}

export function stepGithubSheet(
  sheet: GithubSheet,
  event: GithubSheetEvent,
): GithubSheet {
  switch (event.kind) {
    case "opened":
      if (sameTarget(sheet.target, event.target)) return sheet
      return { ...closedSheet, seq: sheet.seq, target: event.target, phase: "loading" }
    case "closed":
      return { ...closedSheet, seq: sheet.seq }
    case "asked":
      if (sheet.target === null || event.seq <= sheet.seq) return sheet
      return {
        ...sheet,
        seq: event.seq,
        inflight: true,
        again: false,
        phase: sheet.read ? "revalidating" : "loading",
      }
    case "answered": {
      if (sheet.target === null || event.seq !== sheet.seq || !sheet.inflight)
        return sheet
      if (sheet.read !== null && event.read.readAt < sheet.read.readAt)
        return { ...sheet, inflight: false, phase: shown(sheet.read) }
      return {
        ...sheet,
        inflight: false,
        read: event.read,
        refusal: null,
        phase: shown(event.read),
      }
    }
    case "refused": {
      if (sheet.target === null || event.seq !== sheet.seq || !sheet.inflight)
        return sheet
      if (dropsData.has(event.code))
        return {
          ...sheet,
          inflight: false,
          read: null,
          refusal: event.code,
          phase: "refused",
        }
      if (sheet.read !== null)
        return { ...sheet, inflight: false, refusal: event.code, phase: "stale" }
      return {
        ...sheet,
        inflight: false,
        refusal: event.code,
        phase: event.code === "issue_source_rate_limited" ? "rateLimited" : "failed",
      }
    }
    case "changed":
      if (!sameTarget(sheet.target, event.target)) return sheet
      return { ...sheet, again: true }
  }
}

export function githubSheetOwesAsk(sheet: GithubSheet): boolean {
  return sheet.target !== null && !sheet.inflight && sheet.again
}

export const pollWhileRunningMs = 30_000
export const pollMs = 300_000

export function githubPollDelay(read: IssueReadGithubResult | null, now: number): number {
  if (read?.retryAt !== undefined && read.retryAt > now) return read.retryAt - now
  return read?.pullRequests.some((pull) => pull.roll === "running")
    ? pollWhileRunningMs
    : pollMs
}

export type GithubRoll = IssueGithubPull["roll"]
