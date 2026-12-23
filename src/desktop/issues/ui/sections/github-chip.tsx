import { useEffect, useMemo, useState } from "react"
import type { IssueCard } from "@nessa/client/internal"
import { useWorkspaceSelector } from "../../../workspace/adapters/store/hooks"
import { selectGithubSheet } from "../../adapters/store/issues-store"
import type { GithubSheet } from "../../model/github-sheet"
import { chipShown, rollWord } from "../../model/github-view"
import { GithubMark } from "../issue-glyphs"
import { useIssues } from "../issues-context"
import { GithubSheetView, RollMark } from "../github-sheet"

export function useGithubSheet(): GithubSheet {
  return useWorkspaceSelector((state) =>
    selectGithubSheet(state as unknown as Parameters<typeof selectGithubSheet>[0]),
  )
}

export function GithubChip({ project, card }: { project: string; card: IssueCard }) {
  const issues = useIssues()
  const links = useMemo(
    () =>
      card.external
        .filter((link) => link.source === "github")
        .map((link) => link.reference),
    [card.external],
  )
  const linked = links.length > 0
  const sheet = useGithubSheet()
  const [open, setOpen] = useState(false)
  useEffect(() => {
    if (!linked) return
    issues.github.open({ project, issueId: card.issueId })
    return () => issues.github.close()
  }, [issues, linked, project, card.issueId])
  const mine = sheet.target?.project === project && sheet.target.issueId === card.issueId
  const read = mine ? sheet.read : null
  const shown = chipShown(links, read, card.mirrorOf?.reference)
  if (!shown) return null
  return (
    <>
      <button
        type="button"
        className="issue-prop issue-git-chip"
        title={shown.roll ? `${rollWord(shown.roll)} · GitHub details` : "GitHub details"}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        <GithubMark />
        <span className="issue-git-number">{shown.number}</span>
        {shown.roll ? <RollMark roll={shown.roll} size={12} /> : null}
        {shown.more > 0 ? <span className="issue-prop-more">+{shown.more}</span> : null}
      </button>
      {open ? (
        <GithubSheetView
          sheet={mine ? sheet : null}
          onRetry={() => issues.github.refresh()}
          onClose={() => setOpen(false)}
        />
      ) : null}
    </>
  )
}
