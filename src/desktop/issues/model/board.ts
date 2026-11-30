/**
 * The board's columns and which moves the person may make between them (the
 * drag table in the desktop contract). A move is a request: the copy draws it
 * as pending until the gateway answers (`issue-copy.ts`, rule 7).
 */

export type IssueStatusId =
  "backlog" | "todo" | "working" | "review" | "done" | "canceled"

/** The board's columns, left to right. Canceled lives behind the filter. */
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

/** The call one move makes. `pickThread` asks the person which thread leads first. */
export type BoardMove =
  | { kind: "setStatus"; action: "close" | "cancel" | "reopen" | "park" | "unpark" }
  | { kind: "handOff"; threadId: null }
  | { kind: "pickThread" }

/** What the board knows of a card when it decides a move. */
export interface MoveSubject {
  readonly status: IssueStatusId
  /** The issue mirrors an outside tracker's issue (the project's issue source). */
  readonly mirror: boolean
  /** GitHub closed the mirrored issue; only GitHub reopens it. */
  readonly closedAtSource?: boolean
}

const open: readonly IssueStatusId[] = ["backlog", "todo", "working", "review"]

/**
 * The move the person makes by dropping a card from its column on another,
 * or the reason the column refuses it, in the column's own words. Review, and
 * moving work back to Working, belong to the lead thread.
 */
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

/** Board cards have a fixed height so long columns can be windowed. */
export const boardCardHeight = 84

/**
 * The narrowest container the board fits in: five columns at their least
 * width and the gaps between them. Below it the layout shows the list.
 */
export function boardFits(containerWidth: number, columnMin = 184, gap = 12): boolean {
  const columns = boardColumns.length
  return containerWidth >= columns * columnMin + (columns - 1) * gap
}

/** How long a closed issue stays on the Done column (the page's `closedSince`). */
export const doneColumnDays = 14

/**
 * How a GitHub source's syncs stand, in the board's words, apart from the
 * feed: the board can be Live while GitHub itself cannot be read. Nothing is
 * said while syncs go well.
 */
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

/** The refusal codes the board says in its own words; anything else is said plainly. */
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
