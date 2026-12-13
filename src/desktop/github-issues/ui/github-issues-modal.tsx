import { useEffect, useRef, useState, type ReactNode } from "react"
import {
  ArrowRight,
  ArrowUpRight,
  CircleCheck,
  CircleDot,
  CircleX,
  Code2,
  ExternalLink,
  GitMerge,
  GitPullRequest,
  GitPullRequestClosed,
  GitPullRequestDraft,
  Github,
  LoaderCircle,
  TriangleAlert,
  X,
} from "lucide-react"
import {
  CHECKS_LABELS,
  REVIEW_LABELS,
  formatAge,
  initialsOf,
  safeHttpsUrl,
  type FeedItem,
  type GithubIssueItem,
  type GithubPullItem,
} from "../model/github-issues-model"
import { GithubActivity, GithubMarkdown } from "./github-activity"
import { useGithubOpenUrl } from "./github-issues-context"
import { GithubPrCodeModal } from "./github-pr-code-modal"

export function StateGlyph({ item }: { item: FeedItem }) {
  if (item.kind === "issue") {
    return item.state === "open" ? (
      <span className="gh-state open" aria-label="Open">
        <CircleDot />
      </span>
    ) : (
      <span className="gh-state closed" aria-label="Closed">
        <CircleCheck />
      </span>
    )
  }
  switch (item.state) {
    case "open":
      return (
        <span className="gh-state open" aria-label="Open">
          <GitPullRequest />
        </span>
      )
    case "draft":
      return (
        <span className="gh-state draft" aria-label="Draft">
          <GitPullRequestDraft />
        </span>
      )
    case "merged":
      return (
        <span className="gh-state merged" aria-label="Merged">
          <GitMerge />
        </span>
      )
    case "closed":
      return (
        <span className="gh-state closed" aria-label="Closed">
          <GitPullRequestClosed />
        </span>
      )
  }
}

function stateLabel(item: FeedItem): string {
  if (item.kind === "issue") return item.state === "open" ? "Open" : "Closed"
  switch (item.state) {
    case "open":
      return "Open"
    case "draft":
      return "Draft"
    case "merged":
      return "Merged"
    case "closed":
      return "Closed"
  }
}

export function ChecksGlyph({ status }: { status: GithubPullItem["checks"] }) {
  if (status === "pass") {
    return (
      <span className="ic gh-ck ok" title={CHECKS_LABELS.pass}>
        <CircleCheck />
      </span>
    )
  }
  if (status === "fail") {
    return (
      <span className="ic gh-ck bad" title={CHECKS_LABELS.fail}>
        <CircleX />
      </span>
    )
  }
  return (
    <span className="ic gh-ck wait" title={CHECKS_LABELS.pending}>
      <LoaderCircle className="gh-spin" />
    </span>
  )
}

function LinkCard({
  target,
  onJump,
}: {
  target: FeedItem | null
  onJump: (item: FeedItem) => void
}) {
  if (!target) return null
  return (
    <button type="button" className="gh-link" onClick={() => onJump(target)}>
      <StateGlyph item={target} />
      <span>{target.title}</span>
      <span className="s">
        {target.kind === "pr" ? "PR" : "Issue"} #{target.number} · {stateLabel(target)}
        <ArrowUpRight />
      </span>
    </button>
  )
}

export function GithubDetailModal({
  item,
  viewerLogin,
  nowMs,
  linkedItem,
  onClose,
  onJump,
  renderIssueThread,
  renderPullReview,
}: {
  item: FeedItem
  viewerLogin: string
  positionText?: string
  nowMs: number
  linkedItem: FeedItem | null
  onClose: () => void
  onJump: (target: FeedItem) => void
  renderIssueThread?: (issue: GithubIssueItem) => ReactNode
  renderPullReview?: (pull: GithubPullItem) => ReactNode
}) {
  const closeRef = useRef<HTMLButtonElement>(null)
  const openUrl = useGithubOpenUrl()
  const safeItemUrl = safeHttpsUrl(item.url)
  const [showCode, setShowCode] = useState(false)

  useEffect(() => {
    setShowCode(false)
  }, [item.key])

  useEffect(() => {
    closeRef.current?.focus()
  }, [])

  const failingRuns =
    item.kind === "pr" ? item.checkRuns.filter((r) => r.status === "fail") : []

  return (
    <>
      <div
        className="gh-scrim"
        onClick={(e) => {
          if (e.target === e.currentTarget) onClose()
        }}
      >
        <div
          className="gh-modal"
          role="dialog"
          aria-modal="true"
          aria-labelledby="gh-modal-title"
        >
          <div className="gh-mhead">
            <Github />
            <span>
              {item.repo} · {item.kind === "pr" ? "PR " : ""}#{item.number}
            </span>
            <span className="sp" />
            {item.kind === "pr" ? (
              <button
                type="button"
                className="gh-code-btn gh-code-btn-head"
                onClick={() => setShowCode(true)}
              >
                <Code2 />
                <span>Code</span>
              </button>
            ) : null}
            {safeItemUrl ? (
              <button
                type="button"
                className="gh-ibtn"
                aria-label="Open on GitHub"
                title="Open on GitHub"
                onClick={() => openUrl(safeItemUrl)}
              >
                <ExternalLink />
              </button>
            ) : null}
            <button
              ref={closeRef}
              type="button"
              className="gh-ibtn"
              aria-label="Close"
              onClick={onClose}
            >
              <X />
            </button>
          </div>

          <div className="gh-mbody">
            <div className="gh-mmain">
              <h2 id="gh-modal-title">{item.title}</h2>
              {item.kind === "pr" ? (
                <div className="gh-branch">
                  <code>{item.branch}</code>
                  <ArrowRight />
                  <code>{item.base}</code>
                  <span className="gh-add">+{item.additions.toLocaleString()}</span>
                  <span className="gh-del">−{item.deletions.toLocaleString()}</span>
                </div>
              ) : null}
              {item.body ? (
                <GithubMarkdown body={item.body} className="gh-md-desc" />
              ) : null}
              <LinkCard target={linkedItem} onJump={onJump} />
              {item.kind === "issue" ? (
                renderIssueThread ? (
                  renderIssueThread(item)
                ) : (
                  <GithubActivity
                    key={item.key}
                    item={item}
                    viewerLogin={viewerLogin}
                    nowMs={nowMs}
                  />
                )
              ) : renderPullReview ? (
                renderPullReview(item)
              ) : (
                <GithubActivity
                  key={item.key}
                  item={item}
                  viewerLogin={viewerLogin}
                  nowMs={nowMs}
                />
              )}
            </div>

            <aside className="gh-mside">
              <div className="gh-prop">
                <div className="k">State</div>
                <div className="v">
                  <StateGlyph item={item} />
                  <span>{stateLabel(item)}</span>
                </div>
              </div>

              {item.kind === "issue" ? (
                <>
                  <div className="gh-prop">
                    <div className="k">Assignee</div>
                    <div className="v">
                      {item.assignee ? (
                        <>
                          <span className="gh-av">{initialsOf(item.assignee)}</span>
                          <span>{item.assignee}</span>
                        </>
                      ) : (
                        <span style={{ color: "var(--gh-muted)" }}>Unassigned</span>
                      )}
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Labels</div>
                    <div className="v">
                      {item.labels.length > 0 ? (
                        item.labels.map((label) => (
                          <span key={label} className="gh-tag">
                            {label}
                          </span>
                        ))
                      ) : (
                        <span style={{ color: "var(--gh-muted)" }}>None</span>
                      )}
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Repository</div>
                    <div className="v">{item.fullRepo}</div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Opened by</div>
                    <div className="v">
                      {item.author} · {formatAge(item.createdAtMs, nowMs)} ago
                    </div>
                  </div>
                </>
              ) : (
                <>
                  <div className="gh-prop">
                    <div className="k">Code</div>
                    <div className="v">
                      <button
                        type="button"
                        className="gh-code-btn"
                        onClick={() => setShowCode(true)}
                      >
                        <Code2 />
                        <span>Browse code</span>
                      </button>
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Review</div>
                    <div className="v">
                      <span
                        className={`gh-rev ${
                          item.review === "approved"
                            ? "ok"
                            : item.review === "changes"
                              ? "bad"
                              : ""
                        }`}
                      >
                        {REVIEW_LABELS[item.review]}
                      </span>
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Checks</div>
                    <div className="v">
                      <ChecksGlyph status={item.checks} />
                      <span style={{ color: "var(--gh-muted)" }}>
                        {failingRuns.length > 0
                          ? `${failingRuns.length} of ${item.checkRuns.length} failing`
                          : CHECKS_LABELS[item.checks]}
                      </span>
                      {failingRuns.length > 0 ? (
                        <div className="gh-mini">
                          {failingRuns.map((run, idx) => (
                            <span key={`${idx}:${run.name}`}>{run.name}</span>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  </div>
                  {item.open ? (
                    <div className="gh-prop">
                      <div className="k">Merge</div>
                      <div className="v">
                        {item.hasConflicts ? (
                          <>
                            <TriangleAlert className="gh-cf" />
                            <span>Conflicts with {item.base}</span>
                          </>
                        ) : (
                          <span style={{ color: "var(--gh-muted)" }}>No conflicts</span>
                        )}
                      </div>
                    </div>
                  ) : null}
                  <div className="gh-prop">
                    <div className="k">Reviewers</div>
                    <div className="v">
                      {item.reviewers.length > 0 ? (
                        item.reviewers.map((reviewer) => (
                          <span key={reviewer} className="gh-av" title={reviewer}>
                            {initialsOf(reviewer)}
                          </span>
                        ))
                      ) : (
                        <span style={{ color: "var(--gh-muted)" }}>None yet</span>
                      )}
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Labels</div>
                    <div className="v">
                      {item.labels.length > 0 ? (
                        item.labels.map((label) => (
                          <span key={label} className="gh-tag">
                            {label}
                          </span>
                        ))
                      ) : (
                        <span style={{ color: "var(--gh-muted)" }}>None</span>
                      )}
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Author</div>
                    <div className="v">
                      <span className="gh-av">{initialsOf(item.author)}</span>
                      <span>{item.author}</span>
                    </div>
                  </div>
                  <div className="gh-prop">
                    <div className="k">Repository</div>
                    <div className="v">{item.fullRepo}</div>
                  </div>
                </>
              )}
            </aside>
          </div>
        </div>
      </div>
      {showCode && item.kind === "pr" ? (
        <GithubPrCodeModal pull={item} onClose={() => setShowCode(false)} />
      ) : null}
    </>
  )
}
