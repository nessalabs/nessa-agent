export type AccessMode = "ask" | "auto" | "full"

const rank: Record<AccessMode, number> = { ask: 0, auto: 1, full: 2 }

export function atLeast(now: AccessMode | undefined, mode: AccessMode): boolean {
  return now !== undefined && rank[now] >= rank[mode]
}

export type AnswerOutcome = "sent" | "gone" | "failed"

export type RaiseOutcome = "taken" | "pending" | "changing" | "refused"

export type ApprovalEnding = "changing" | "refused" | "changed-elsewhere" | "not-sent"

export interface ApprovalSnapshot {
  readonly askId: string | undefined
  readonly runsAt: AccessMode | undefined
  readonly underway: AccessMode | undefined
  readonly working: boolean
  readonly revision: string | number | undefined
}

export type AccessApproval<Ask> =
  | { readonly state: "raising"; readonly ask: Ask; readonly mode: AccessMode }
  | {
      readonly state: "waiting"
      readonly ask: Ask
      readonly mode: AccessMode
      readonly takenAt: string | number | undefined
    }
  | { readonly state: "due"; readonly ask: Ask; readonly mode: AccessMode }
  | { readonly state: "answering"; readonly ask: Ask; readonly mode: AccessMode }
  | { readonly state: "approved"; readonly ask: Ask; readonly mode: AccessMode }
  | {
      readonly state: "ended"
      readonly ask: Ask
      readonly mode: AccessMode
      readonly ending: ApprovalEnding
    }

export type ApprovalEvent<Ask> =
  | { readonly kind: "approve"; readonly ask: Ask; readonly mode: AccessMode }
  | {
      readonly kind: "raised"
      readonly outcome: RaiseOutcome
      readonly snapshot: ApprovalSnapshot
    }
  | { readonly kind: "snapshot"; readonly snapshot: ApprovalSnapshot }
  | { readonly kind: "answering" }
  | { readonly kind: "answered"; readonly sent: boolean }

export function stepApproval<Ask extends { readonly askId: string }>(
  approval: AccessApproval<Ask> | undefined,
  event: ApprovalEvent<Ask>,
): AccessApproval<Ask> | undefined {
  if (event.kind === "approve") {
    if (approval && approval.state !== "ended") return approval
    return { state: "raising", ask: event.ask, mode: event.mode }
  }
  if (!approval) return approval
  const { ask, mode } = approval
  switch (event.kind) {
    case "raised":
      if (approval.state !== "raising") return approval
      if (event.snapshot.askId !== ask.askId) return undefined
      if (event.outcome !== "taken" && event.outcome !== "pending")
        return { state: "ended", ask, mode, ending: event.outcome }
      return stepApproval<Ask>(
        { state: "waiting", ask, mode, takenAt: event.snapshot.revision },
        { kind: "snapshot", snapshot: event.snapshot },
      )
    case "answering":
      return approval.state === "due" ? { state: "answering", ask, mode } : approval
    case "answered":
      if (approval.state !== "answering") return approval
      return event.sent
        ? { state: "approved", ask, mode }
        : { state: "ended", ask, mode, ending: "not-sent" }
    case "snapshot": {
      const now = event.snapshot
      switch (approval.state) {
        case "answering":
          return approval
        case "approved":
          if (now.askId !== undefined && now.askId !== ask.askId) return undefined
          if (now.runsAt !== undefined && !atLeast(now.runsAt, mode)) return undefined
          return approval

        case "raising":
        case "due":
        case "ended":
          return now.askId === ask.askId ? approval : undefined
        case "waiting":
          if (now.askId !== ask.askId) return undefined
          if (now.underway !== undefined)
            return atLeast(now.underway, mode)
              ? approval
              : { state: "ended", ask, mode, ending: "changed-elsewhere" }
          if (now.working) return approval
          if (atLeast(now.runsAt, mode)) return { state: "due", ask, mode }
          if (now.runsAt === undefined || now.revision === approval.takenAt)
            return approval
          return { state: "ended", ask, mode, ending: "changed-elsewhere" }
      }
    }
  }
}
