export type IssueStatusId =
  "backlog" | "todo" | "working" | "review" | "done" | "canceled"

export const boardColumns = [
  { id: "backlog", label: "Backlog" },
  { id: "todo", label: "Todo" },
  { id: "working", label: "Working" },
  { id: "review", label: "Review" },
  { id: "done", label: "Done" },
] as const satisfies readonly { id: IssueStatusId; label: string }[]

export const statusLabels: Readonly<Record<IssueStatusId, string>> = {
  backlog: "Backlog",
  todo: "Todo",
  working: "Working",
  review: "Review",
  done: "Done",
  canceled: "Canceled",
}

export type BoardMove =
  | { kind: "setStatus"; action: "close" | "cancel" | "reopen" | "park" | "unpark" }
  | { kind: "handOff"; threadId: null }
  | { kind: "pickThread" }

export interface MoveSubject {
  readonly status: IssueStatusId
  readonly mirror: boolean
  readonly closedAtSource?: boolean
}

const open: readonly IssueStatusId[] = ["backlog", "todo", "working", "review"]

export function boardMove(subject: MoveSubject, to: IssueStatusId): BoardMove | string {
  const from = subject.status
  if (from === to) return "It is already here."
  if (to === "review") return "Only the lead thread asks for review."
  if (to === "canceled") return { kind: "setStatus", action: "cancel" }
  if (to === "done") {
    return open.includes(from) ? { kind: "setStatus", action: "close" } : "It is closed."
  }
  if (to === "working") {
    if (from === "todo" || from === "backlog") return { kind: "pickThread" }
    return "Only the lead thread moves work back to Working."
  }
  if (to === "todo") {
    if (from === "backlog") return { kind: "setStatus", action: "unpark" }
    if (from === "working" || from === "review")
      return { kind: "handOff", threadId: null }
    if (from === "done" || from === "canceled") {
      if (subject.mirror && subject.closedAtSource) return "It is closed on GitHub."
      return { kind: "setStatus", action: "reopen" }
    }
  }
  if (to === "backlog") {
    if (from === "todo") return { kind: "setStatus", action: "park" }
    return "Only work in Todo goes back to the backlog."
  }
  return "That move does not exist."
}

export const boardCardHeight = 84

export function boardFits(containerWidth: number, columnMin = 160, gap = 12): boolean {
  const columns = boardColumns.length
  return containerWidth >= columns * columnMin + (columns - 1) * gap
}

export const doneColumnDays = 14

export function syncText(sync: {
  readonly state: "off" | "idle" | "syncing"
  readonly lastOutcome?: string
  readonly readSoFar?: number
}): string | undefined {
  if (sync.state === "off") return undefined
  switch (sync.lastOutcome) {
    case "paging":
      return sync.readSoFar === undefined
        ? "Reading the repository from GitHub…"
        : `Reading the repository from GitHub… ${sync.readSoFar.toLocaleString()} so far`
    case "not_connected":
      return "GitHub isn’t signed in, so these may be out of date. Connect it in Settings."
    case "unauthorized":
      return "GitHub refused this sign-in, so these may be out of date."
    case "not_found":
      return "GitHub has no such repository for this sign-in."
    case "unreachable":
      return "GitHub didn’t answer. Trying again."
    case "rate_limited":
      return "GitHub asked to wait. Trying again soon."
    case "too_many_changes":
      return "Too much changed on GitHub at once. Reading it again from the start."
    default:
      return undefined
  }
}

export function refusalText(code: string | undefined): string {
  switch (code) {
    case "issue_stale":
      return "It changed since you moved it. It is back where it is now."
    case "issue_status_move":
      return "That move does not exist from there."
    case "issue_closed":
      return "It is closed."
    case "issue_mirror_field":
      return "GitHub owns that."
    case "issue_not_permitted":
      return "You no longer have this project."
    case "issue_project_not_found":
      return "This project was deleted."
    case "issue_thread_not_found":
      return "That thread is gone."
    case "issue_thread_not_started":
      return "Its agent could not start a thread. Nothing changed."
    case "issue_too_many_helpers":
      return "It already has 16 helpers."
    case "issues_not_offered":
      return "This gateway does not keep issues."
    case "not_movable":
      return "The board changed while you chose. Nothing was moved."
    case "issues_unavailable":
      return "The gateway could not read its issues."
    case undefined:
      return "The gateway did not answer. Nothing was sent again."
    default:
      return "The gateway refused the move."
  }
}
