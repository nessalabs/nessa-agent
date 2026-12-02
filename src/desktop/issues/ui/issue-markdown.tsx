import { Fragment, useCallback } from "react"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectProjectSource } from "../adapters/store/issues-store"
import { githubReferences } from "../model/github-refs"
import { GithubMark } from "./issue-glyphs"

function useProjectRepository(project: string): string | undefined {
  return useWorkspaceSelector((state) => {
    const source = selectProjectSource(
      state as unknown as Parameters<typeof selectProjectSource>[0],
      project,
    )
    return typeof source === "object" && source.kind === "github"
      ? source.repository
      : undefined
  })
}

export function IssueMarkdown({
  project,
  children,
}: {
  project: string
  children: string
}) {
  const repository = useProjectRepository(project)
  const renderText = useCallback(
    (text: string) => {
      const runs = githubReferences(text, repository)
      if (runs.every((run) => run.kind === "text")) return text
      return runs.map((run, index) =>
        run.kind === "text" ? (
          <Fragment key={index}>{run.text}</Fragment>
        ) : (
          <a
            key={index}
            className="issue-git-ref"
            href={run.url}
            target="_blank"
            rel="noreferrer"
            title="Open on GitHub"
          >
            <GithubMark />
            {run.text}
          </a>
        ),
      )
    },
    [repository],
  )
  return <ReplyMarkdown renderText={renderText}>{children}</ReplyMarkdown>
}
