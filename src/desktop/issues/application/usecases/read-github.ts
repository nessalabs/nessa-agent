import { NessaRpcError, type IssueGithubRefresh } from "@nessa/client/internal"
import {
  githubPollDelay,
  githubSheetOwesAsk,
  type GithubSheet,
  type GithubSheetEvent,
  type GithubSheetTarget,
} from "../../model/github-sheet"
import type { IssuesGateway, IssuesTimers } from "../ports"

export interface GithubSheetContext {
  readonly gateway: (project: string) => IssuesGateway | undefined
  readonly timers: IssuesTimers
  readonly sheet: () => GithubSheet
  readonly step: (event: GithubSheetEvent) => void
}

export interface GithubSheetReader {
  open(target: GithubSheetTarget): void
  close(): void
  refresh(): void
  changed(target: GithubSheetTarget): void
}

function codeOf(error: unknown): string {
  return error instanceof NessaRpcError ? error.code : "issue_source_unreachable"
}

export function githubSheetReader(context: GithubSheetContext): GithubSheetReader {
  const { gateway, timers, sheet, step } = context
  let cancelPoll: (() => void) | undefined

  function poll() {
    cancelPoll?.()
    cancelPoll = undefined
    const now = sheet()
    if (now.target === null) return
    cancelPoll = timers.after(githubPollDelay(now, timers.now()), () => {
      cancelPoll = undefined
      if (sheet().inflight) return
      ask("cached")
    })
  }

  function settled() {
    if (githubSheetOwesAsk(sheet())) ask("cached")
    else poll()
  }

  function ask(refresh: IssueGithubRefresh) {
    const now = sheet()
    const target = now.target
    if (target === null) return
    const projectGateway = gateway(target.project)
    const seq = now.seq + 1
    step({ kind: "asked", seq })
    if (!projectGateway) {
      step({ kind: "refused", seq, code: "issue_source_not_connected" })
      return
    }
    projectGateway.readGithub(target.issueId, refresh).then(
      (read) => {
        step({ kind: "answered", seq, read })
        if (sheet().seq === seq) settled()
      },
      (error: unknown) => {
        step({ kind: "refused", seq, code: codeOf(error) })
        if (sheet().seq === seq) settled()
      },
    )
  }

  return {
    open(target) {
      const before = sheet().target
      step({ kind: "opened", target })
      if (before?.project !== target.project || before.issueId !== target.issueId)
        ask("cached")
    },
    close() {
      cancelPoll?.()
      cancelPoll = undefined
      step({ kind: "closed" })
    },
    refresh() {
      ask("now")
    },
    changed(target) {
      step({ kind: "changed", target })
      if (githubSheetOwesAsk(sheet())) ask("cached")
    },
  }
}
