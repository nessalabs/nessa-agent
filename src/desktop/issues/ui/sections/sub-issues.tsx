import type { IssueCard } from "@nessa/client"

export interface SubIssuesProps {
  readonly project: string
  readonly card: IssueCard
  readonly variant: "peek" | "page"
  readonly onOpenIssue: (issueId: string) => void
}

export function SubIssues({ card }: SubIssuesProps) {
  if (card.childCount === 0) return null
  return (
    <p className="issue-subs-line">
      <strong>Sub-issues</strong>
      <span>{card.childCount}</span>
    </p>
  )
}
