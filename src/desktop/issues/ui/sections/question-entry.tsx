import type { IssueEntry } from "@nessa/client"
import type { ReactNode } from "react"

export interface QuestionEntryProps {
  readonly project: string
  readonly issueId: string
  readonly entry: IssueEntry
  readonly decision: NonNullable<IssueEntry["decision"]>
  readonly onOpenThread: (threadId: string) => void
  readonly children: ReactNode
}

export function QuestionEntry({ children }: QuestionEntryProps) {
  return <>{children}</>
}
