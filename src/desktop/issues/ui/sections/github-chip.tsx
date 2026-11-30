import type { IssueCard } from "@nessa/client"
import { GithubMark } from "../issue-glyphs"

export function GithubChip({ card }: { card: IssueCard }) {
  const github = card.external.filter((link) => link.source === "github")
  if (github.length === 0) return null
  return (
    <span className="issue-prop">
      <GithubMark />
      {github[0]?.reference.replace(/^.*#/, "#")}
      {github.length > 1 ? (
        <span className="issue-prop-more">+{github.length - 1}</span>
      ) : null}
    </span>
  )
}
