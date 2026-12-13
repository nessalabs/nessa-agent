import { useEffect, useMemo, useState, type ReactNode } from "react"
import {
  ReplyMarkdown,
  type ReplyMarkdownComponents,
} from "@nessa-ui/react/reply-markdown"
import {
  ArrowUp,
  Check,
  CircleDot,
  GitPullRequest,
  MoreHorizontal,
  Paperclip,
  SmilePlus,
  UserCheck,
} from "lucide-react"
import type { GithubFeedComment } from "@nessa/client"
import {
  formatAge,
  initialsOf,
  safeHttpsUrl,
  type FeedItem,
} from "../model/github-issues-model"
import { splitGithubMarkdown } from "../model/github-markdown"
import { useGithubFeedGateway, useGithubOpenUrl } from "./github-issues-context"

export function GithubMarkdown({
  body,
  className = "gh-act-body",
}: {
  body: string
  className?: string
}) {
  const openUrl = useGithubOpenUrl()
  const segments = useMemo(() => splitGithubMarkdown(body), [body])
  const components = useMemo<ReplyMarkdownComponents>(
    () => ({
      a: ({ href, children }: Record<string, unknown> & { children?: ReactNode }) => {
        const safe = typeof href === "string" ? safeHttpsUrl(href) : undefined
        if (!safe) return <span>{children}</span>
        return (
          <a
            href={safe}
            onClick={(event) => {
              event.preventDefault()
              openUrl(safe)
            }}
          >
            {children}
          </a>
        )
      },
    }),
    [openUrl],
  )

  if (segments.length === 0) return null

  return (
    <div className={`gh-md ${className}`}>
      {segments.map((segment, index) =>
        segment.kind === "details" ? (
          <details key={index} className="gh-md-details" open={segment.open || undefined}>
            <summary className="gh-md-summary">
              <ReplyMarkdown components={components}>{segment.summary}</ReplyMarkdown>
            </summary>
            {segment.body ? (
              <div className="gh-md-details-body">
                <ReplyMarkdown components={components}>{segment.body}</ReplyMarkdown>
              </div>
            ) : null}
          </details>
        ) : (
          <ReplyMarkdown key={index} components={components}>
            {segment.text}
          </ReplyMarkdown>
        ),
      )}
    </div>
  )
}

function CommentAvatar({ login, avatarUrl }: { login: string; avatarUrl?: string }) {
  const safeAvatar = safeHttpsUrl(avatarUrl)
  if (safeAvatar) {
    return <img className="gh-act-av-img" src={safeAvatar} alt="" />
  }
  return <span className="gh-av">{initialsOf(login)}</span>
}

export function GithubActivity({
  item,
  viewerLogin,
  nowMs,
}: {
  item: FeedItem
  viewerLogin: string
  nowMs: number
}) {
  const gateway = useGithubFeedGateway()
  const openOnGithub = useGithubOpenUrl()
  const [comments, setComments] = useState<readonly GithubFeedComment[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [draft, setDraft] = useState("")
  const [replyDrafts, setReplyDrafts] = useState<Readonly<Record<number, string>>>({})

  useEffect(() => {
    let cancelled = false
    if (!gateway?.readComments) {
      setComments([])
      setLoading(false)
      setError(null)
      return
    }
    const cached = gateway.peekComments?.(item.fullRepo, item.number)
    if (cached) {
      setComments(cached.comments)
      setLoading(false)
    } else {
      setComments([])
      setLoading(true)
    }
    setError(null)
    void gateway.readComments(item.fullRepo, item.number).then((outcome) => {
      if (cancelled) return
      setLoading(false)
      if (outcome.ok) {
        setComments(outcome.comments)
      } else if (!cached) {
        setError(outcome.sentence)
      }
    })
    return () => {
      cancelled = true
    }
  }, [gateway, item.fullRepo, item.number])

  return (
    <section className="gh-act" aria-label="Activity">
      <div className="gh-act-heading">Activity</div>

      <div className="gh-act-event">
        <span className="gh-act-ev-icon open">
          {item.kind === "pr" ? <GitPullRequest /> : <CircleDot />}
        </span>
        <span>
          Opened by <b>{item.author}</b> · {formatAge(item.createdAtMs, nowMs)} ago
        </span>
      </div>

      {loading ? (
        <div className="gh-act-event muted">Loading comments…</div>
      ) : error ? (
        <div className="gh-act-event muted">{error}</div>
      ) : (
        comments.map((comment) => {
          const replyText = Object.hasOwn(replyDrafts, comment.id)
            ? (replyDrafts[comment.id] ?? "")
            : ""
          return (
            <article key={comment.id} className="gh-act-card">
              <header className="gh-act-card-head">
                <CommentAvatar
                  login={comment.author}
                  avatarUrl={comment.authorAvatarUrl}
                />
                <span className="gh-act-author">{comment.author}</span>
                <span className="gh-act-age">
                  {formatAge(comment.createdAtMs, nowMs)} ago
                </span>
                <span className="gh-act-tools">
                  <button
                    type="button"
                    className="gh-act-tool"
                    aria-label="React on GitHub"
                    title="React on GitHub"
                    onClick={() => openOnGithub(comment.url)}
                  >
                    <SmilePlus />
                  </button>
                  <button
                    type="button"
                    className="gh-act-tool"
                    aria-label="View on GitHub"
                    title="View on GitHub"
                    onClick={() => openOnGithub(comment.url)}
                  >
                    <Check />
                  </button>
                  <button
                    type="button"
                    className="gh-act-tool"
                    aria-label="Open comment on GitHub"
                    title="Open comment on GitHub"
                    onClick={() => openOnGithub(comment.url)}
                  >
                    <MoreHorizontal />
                  </button>
                </span>
              </header>

              <GithubMarkdown body={comment.body} />

              <form
                className="gh-act-reply"
                onSubmit={(e) => {
                  e.preventDefault()
                  openOnGithub(comment.url)
                }}
              >
                <span className="gh-av">{initialsOf(viewerLogin || item.author)}</span>
                <input
                  value={replyText}
                  placeholder="Leave a reply…"
                  aria-label={`Reply to ${comment.author}`}
                  onChange={(e) =>
                    setReplyDrafts((prev) => ({ ...prev, [comment.id]: e.target.value }))
                  }
                />
                <button
                  type="button"
                  className="gh-act-tool"
                  aria-label="Open on GitHub to attach"
                  onClick={() => openOnGithub(comment.url)}
                >
                  <Paperclip />
                </button>
                <button
                  type="submit"
                  className="gh-act-send"
                  aria-label="Reply on GitHub"
                  title="Reply on GitHub"
                >
                  <ArrowUp />
                </button>
              </form>
            </article>
          )
        })
      )}

      {item.kind === "pr" && item.reviewers.length > 0 ? (
        <div className="gh-act-event">
          <span className="gh-act-ev-icon">
            <UserCheck />
          </span>
          <span>
            <b>{item.author}</b> requested review from <b>{item.reviewers.join(", ")}</b>{" "}
            · {formatAge(item.updatedAtMs, nowMs)} ago
          </span>
        </div>
      ) : null}

      <form
        className="gh-act-composer"
        onSubmit={(e) => {
          e.preventDefault()
          openOnGithub(`${item.url}#new_comment_field`)
        }}
      >
        <span className="gh-av">{initialsOf(viewerLogin || item.author)}</span>
        <input
          value={draft}
          placeholder="Leave a comment…"
          aria-label="Leave a comment"
          onChange={(e) => setDraft(e.target.value)}
        />
        <button
          type="button"
          className="gh-act-tool"
          aria-label="Open on GitHub to attach"
          onClick={() => openOnGithub(`${item.url}#new_comment_field`)}
        >
          <Paperclip />
        </button>
        <button
          type="submit"
          className="gh-act-send"
          aria-label="Comment on GitHub"
          title="Comment on GitHub"
        >
          <ArrowUp />
        </button>
      </form>
    </section>
  )
}
