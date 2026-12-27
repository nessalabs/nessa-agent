export type ThreadReportOutcome =
  | "completed"
  | "failed"
  | "interrupted"
  | "cancelled"
  | "refused"
  | "output_limit"
  | "request_limit"

export interface ThreadReport {
  readonly thread: string
  readonly execution: string
  readonly outcome: ThreadReportOutcome
}

const heading =
  /^\[Thread report\] Thread (\S+) finished the turn you sent it \(execution ([^)]+)\): ([a-z_]+)\.$/

const outcomes: ReadonlySet<string> = new Set<ThreadReportOutcome>([
  "completed",
  "failed",
  "interrupted",
  "cancelled",
  "refused",
  "output_limit",
  "request_limit",
])

export function threadReportOf(text: string): ThreadReport | null {
  const first = text.split("\n", 1)[0] ?? ""
  const match = heading.exec(first)
  if (!match || !outcomes.has(match[3])) return null
  return {
    thread: match[1],
    execution: match[2],
    outcome: match[3] as ThreadReportOutcome,
  }
}

export function reportVerb(outcome: ThreadReportOutcome): string {
  switch (outcome) {
    case "completed":
      return "responded"
    case "interrupted":
      return "was interrupted"
    case "cancelled":
      return "was stopped"
    case "refused":
      return "declined"
    case "output_limit":
    case "request_limit":
      return "hit its limit"
    case "failed":
      return "failed"
  }
}
