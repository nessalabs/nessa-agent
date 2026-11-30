import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import type { IssueGithubCheck, IssueGithubPull } from "@nessa/client"
import { useNow } from "../../../clock"
import { openSettings } from "../../settings"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import type { GithubSheet } from "../model/github-sheet"
import {
  ageWords,
  checkTime,
  checksDone,
  githubUrl,
  numberOf,
  pullFooter,
  pullMeta,
  rollWord,
  sheetCount,
  sheetNote,
  type GithubRollShown,
} from "../model/github-view"
import { GithubMark } from "./issue-glyphs"

type Mark = "ok" | "fail" | "running" | "waiting"

const rollMarks: Readonly<Record<GithubRollShown, Mark>> = {
  merged: "ok",
  passed: "ok",
  failed: "fail",
  running: "running",
  noChecks: "waiting",
}

const checkMarks: Readonly<Record<IssueGithubCheck["state"], Mark>> = {
  passed: "ok",
  skipped: "waiting",
  failed: "fail",
  running: "running",
  queued: "waiting",
}

function StateMark({ mark, size = 14 }: { mark: Mark; size?: number }) {
  const box = {
    width: size,
    height: size,
    viewBox: "0 0 16 16",
    fill: "none",
    "aria-hidden": true,
    className: "issue-git-mark",
    "data-mark": mark,
  } as const
  switch (mark) {
    case "ok":
      return (
        <svg {...box}>
          <circle cx="8" cy="8" r="6.2" className="issue-git-mark-fill" />
          <path
            d="m5.3 8.2 1.8 1.8 3.6-3.9"
            className="issue-git-mark-ink"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      )
    case "fail":
      return (
        <svg {...box}>
          <circle cx="8" cy="8" r="6.2" className="issue-git-mark-fill" />
          <path
            d="m5.8 5.8 4.4 4.4M10.2 5.8l-4.4 4.4"
            className="issue-git-mark-ink"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
        </svg>
      )
    case "running":
      return (
        <svg {...box}>
          <circle
            cx="8"
            cy="8"
            r="5.6"
            className="issue-git-mark-track"
            strokeWidth="1.3"
          />
          <path
            d="M8 2.4a5.6 5.6 0 0 1 5.6 5.6"
            className="issue-git-mark-arc"
            strokeWidth="1.3"
            strokeLinecap="round"
          />
        </svg>
      )
    case "waiting":
      return (
        <svg {...box}>
          <circle
            cx="8"
            cy="8"
            r="5.6"
            className="issue-git-mark-track"
            strokeWidth="1.3"
            strokeDasharray="2.2 2.2"
          />
        </svg>
      )
  }
}

export function RollMark({ roll, size }: { roll: GithubRollShown; size?: number }) {
  return <StateMark mark={rollMarks[roll]} size={size} />
}

function Checks({
  pull,
  readAt,
  now,
}: {
  pull: IssueGithubPull
  readAt: number
  now: number
}) {
  if (pull.state === "merged" || pull.checks.length === 0) return null
  return (
    <details className="issue-git-checks" open={pull.roll !== "passed"}>
      <summary>
        {rollWord(pull.roll)}
        <span className="issue-git-faint">
          {checksDone(pull)} of {pull.checks.length}
          {pull.checksTruncated ? "+" : ""} · {ageWords(readAt, now)}
        </span>
        <DesktopIcon name="chevronDown" className="issue-git-chevron" />
      </summary>
      <ul>
        {pull.checks.map((check, at) => (
          <li key={`${at}:${check.name}`}>
            <StateMark mark={checkMarks[check.state]} />
            <span className="issue-git-check-name">{check.name}</span>
            <span className="issue-git-faint">{checkTime(check)}</span>
          </li>
        ))}
      </ul>
    </details>
  )
}

function Pull({
  pull,
  readAt,
  now,
}: {
  pull: IssueGithubPull
  readAt: number
  now: number
}) {
  const url = githubUrl(pull.reference, "pull")
  return (
    <section className="issue-git-pull" aria-label={pull.title}>
      <div className="issue-git-pull-head">
        <RollMark roll={pull.roll} />
        <span className="issue-git-pull-title">{pull.title}</span>
        {url ? (
          <a
            className="issue-git-open"
            href={url}
            target="_blank"
            rel="noreferrer"
            title="Open on GitHub"
            aria-label={`Open ${pull.reference} on GitHub`}
          >
            ↗
          </a>
        ) : (
          <span />
        )}
      </div>
      <div className="issue-git-pull-meta">{pullMeta(pull)}</div>
      <Checks pull={pull} readAt={readAt} now={now} />
      <div className="issue-git-pull-foot">{pullFooter(pull)}</div>
    </section>
  )
}

function Note({
  sheet,
  now,
  onRetry,
}: {
  sheet: GithubSheet
  now: number
  onRetry: () => void
}) {
  const note = sheetNote(sheet, now)
  if (!note) return null
  return (
    <div className="issue-git-note" role="status">
      <span>{note.words}</span>
      {note.retry ? (
        <Button variant="plain" size="28" onClick={onRetry}>
          Try again
        </Button>
      ) : null}
      {note.connect ? (
        <Button variant="plain" size="28" onClick={() => openSettings("accounts")}>
          Connect GitHub
        </Button>
      ) : null}
    </div>
  )
}

export function GithubSheetView({
  sheet,
  onRetry,
  onClose,
}: {
  sheet: GithubSheet | null
  onRetry: () => void
  onClose: () => void
}) {
  const now = useNow(30_000)
  const read = sheet?.read ?? null
  return (
    <Dialog
      open
      size="full"
      title="GitHub"
      className="issues-gsheet"
      overlayClassName="issues-gsheet-overlay"
      showCloseButton={false}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <header className="issue-git-head">
        <span>GitHub</span>
        {read ? <span className="issue-git-faint">{sheetCount(read)}</span> : null}
        <span className="issues-spacer" />
        <Button
          variant="plain"
          size="icon-sm"
          aria-label="Close"
          title="Close (Esc)"
          onClick={onClose}
        >
          <DesktopIcon name="close" />
        </Button>
      </header>
      <div className="issue-git-body">
        {sheet ? <Note sheet={sheet} now={now} onRetry={onRetry} /> : null}
        {read && read.pullRequests.length > 0 ? (
          <>
            <h3 className="issue-git-heading">Pull requests</h3>
            {read.pullRequests.map((pull) => (
              <Pull key={pull.reference} pull={pull} readAt={read.readAt} now={now} />
            ))}
          </>
        ) : null}
        {read && read.issues.length > 0 ? (
          <>
            <h3 className="issue-git-heading">Linked GitHub issues</h3>
            <ul className="issue-git-issues">
              {read.issues.map((issue) => {
                const url = githubUrl(issue.reference, "issues")
                return (
                  <li key={issue.reference}>
                    <GithubMark />
                    {url ? (
                      <a
                        href={url}
                        target="_blank"
                        rel="noreferrer"
                        className="issue-git-issue-title"
                      >
                        {issue.title}
                      </a>
                    ) : (
                      <span className="issue-git-issue-title">{issue.title}</span>
                    )}
                    <span className="issue-git-faint">
                      {numberOf(issue.reference)}
                      {issue.closed ? " · closed" : ""}
                    </span>
                  </li>
                )
              })}
            </ul>
          </>
        ) : null}
        {read && read.pullRequests.length === 0 && read.issues.length === 0 ? (
          <p className="issue-git-empty">Nothing on GitHub links to this issue yet.</p>
        ) : null}
        {read?.truncated ? (
          <p className="issue-git-empty">
            Showing the first {read.pullRequests.length} pull requests.
          </p>
        ) : null}
      </div>
    </Dialog>
  )
}
