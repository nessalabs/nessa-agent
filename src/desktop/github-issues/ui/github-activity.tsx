import { isValidElement, useEffect, useMemo, useState, type ReactNode } from "react"
import {
  ReplyMarkdown,
  type ReplyMarkdownComponents,
} from "@nessa-ui/react/reply-markdown"
import {
  ArrowUp,
  CircleDot,
  ExternalLink,
  GitPullRequest,
  Paperclip,
  ThumbsUp,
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

function extractPlainText(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node)
  if (Array.isArray(node)) return node.map(extractPlainText).join("")
  if (isValidElement<{ children?: ReactNode }>(node)) {
    return extractPlainText(node.props.children)
  }
  return ""
}

function deploymentStatusClass(href: string, children: ReactNode): string | undefined {
  if (!href.includes("vercel.com")) return undefined
  const label = extractPlainText(children).trim().toLowerCase()
  if (label === "ready") return "gh-md-status-ready"
  if (label === "error" || label === "failed") return "gh-md-status-bad"
  if (label === "building" || label === "queued") return "gh-md-status-wait"
  return undefined
}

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
        const statusClass = deploymentStatusClass(safe, children)
        return (
          <a
            href={safe}
            className={statusClass}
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
  const [actionError, setActionError] = useState<string | null>(null)
  const [draft, setDraft] = useState("")
  const [sendingDraft, setSendingDraft] = useState(false)
  const [replyDrafts, setReplyDrafts] = useState<Readonly<Record<number, string>>>({})
  const [sendingReplyId, setSendingReplyId] = useState<number | null>(null)
  const [likedIds, setLikedIds] = useState<ReadonlySet<number>>(() => new Set())
  const [likingIds, setLikingIds] = useState<ReadonlySet<number>>(() => new Set())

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
    setActionError(null)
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

  const postComment = async (body: string): Promise<boolean> => {
    const trimmed = body.trim()
    if (!trimmed) return false
    if (!gateway?.addComment) {
      openOnGithub(`${item.url}#new_comment_field`)
      return false
    }
    setActionError(null)
    const outcome = await gateway.addComment(item.fullRepo, item.number, trimmed)
    if (outcome.ok) {
      setComments((prev) =>
        prev.some((c) => c.id === outcome.comment.id) ? prev : [...prev, outcome.comment],
      )
      return true
    }
    setActionError(outcome.sentence)
    return false
  }

  const handleLike = async (comment: GithubFeedComment) => {
    if (!gateway?.reactComment) {
      openOnGithub(comment.url)
      return
    }
    if (likingIds.has(comment.id) || likedIds.has(comment.id)) return
    setActionError(null)
    setLikingIds((prev) => new Set(prev).add(comment.id))
    setLikedIds((prev) => new Set(prev).add(comment.id))
    setComments((prev) =>
      prev.map((c) =>
        c.id === comment.id ? { ...c, likesCount: (c.likesCount ?? 0) + 1 } : c,
      ),
    )
    const outcome = await gateway.reactComment(
      item.fullRepo,
      item.number,
      comment.id,
      "+1",
    )
    setLikingIds((prev) => {
      const next = new Set(prev)
      next.delete(comment.id)
      return next
    })
    if (!outcome.ok) {
      setLikedIds((prev) => {
        const next = new Set(prev)
        next.delete(comment.id)
        return next
      })
      setComments((prev) =>
        prev.map((c) =>
          c.id === comment.id
            ? { ...c, likesCount: Math.max(0, (c.likesCount ?? 1) - 1) }
            : c,
        ),
      )
      setActionError(outcome.sentence)
    }
  }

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
          const likes = comment.likesCount ?? 0
          const liked = likedIds.has(comment.id)
          const sendingReply = sendingReplyId === comment.id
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
                    className={`gh-act-tool gh-act-like ${liked ? "liked" : ""}`}
                    aria-label={liked ? "Liked" : "Like comment"}
                    aria-pressed={liked}
                    title={liked ? "Liked" : "Like comment (+1)"}
                    disabled={likingIds.has(comment.id)}
                    onClick={() => {
                      void handleLike(comment)
                    }}
                  >
                    <ThumbsUp />
                    {likes > 0 ? <span className="gh-act-like-n">{likes}</span> : null}
                  </button>
                  <button
                    type="button"
                    className="gh-act-tool"
                    aria-label="Open comment on GitHub"
                    title="Open comment on GitHub"
                    onClick={() => openOnGithub(comment.url)}
                  >
                    <ExternalLink />
                  </button>
                </span>
              </header>

              <GithubMarkdown body={comment.body} />

              <form
                className="gh-act-reply"
                onSubmit={async (e) => {
                  e.preventDefault()
                  const trimmed = replyText.trim()
                  if (!trimmed || sendingReply) return
                  setSendingReplyId(comment.id)
                  const mention = comment.author.endsWith("[bot]")
                    ? trimmed
                    : `@${comment.author} ${trimmed}`
                  const ok = await postComment(mention)
                  setSendingReplyId(null)
                  if (ok) {
                    setReplyDrafts((prev) => ({ ...prev, [comment.id]: "" }))
                  }
                }}
              >
                <span className="gh-av">{initialsOf(viewerLogin || item.author)}</span>
                <input
                  value={replyText}
                  placeholder="Leave a reply…"
                  aria-label={`Reply to ${comment.author}`}
                  disabled={sendingReply}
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
                  aria-label="Send reply"
                  title="Send reply"
                  disabled={sendingReply || !replyText.trim()}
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

      {actionError ? <div className="gh-act-error">{actionError}</div> : null}

      <form
        className="gh-act-composer"
        onSubmit={async (e) => {
          e.preventDefault()
          const trimmed = draft.trim()
          if (!trimmed || sendingDraft) return
          setSendingDraft(true)
          const ok = await postComment(trimmed)
          setSendingDraft(false)
          if (ok) setDraft("")
        }}
      >
        <span className="gh-av">{initialsOf(viewerLogin || item.author)}</span>
        <input
          value={draft}
          placeholder="Leave a comment…"
          aria-label="Leave a comment"
          disabled={sendingDraft}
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
          aria-label="Post comment"
          title="Post comment"
          disabled={sendingDraft || !draft.trim()}
        >
          <ArrowUp />
        </button>
      </form>
    </section>
  )
}
