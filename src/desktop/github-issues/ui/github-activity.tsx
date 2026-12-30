import {
  isValidElement,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import type { ReplyMarkdownComponents } from "@nessa-ui/react/reply-markdown"
import { AgentMarkdown } from "../../../conversation"
import {
  ArrowUp,
  CircleDot,
  ExternalLink,
  GitPullRequest,
  Paperclip,
  Reply,
  ThumbsUp,
  UserCheck,
} from "lucide-react"
import type { GithubFeedComment } from "@nessa/client/internal"
import { SpeakButton, useSpokenBox } from "../../dictation"
import { formatAge, initialsOf, type FeedItem } from "../model/github-issues-model"
import { safeHttpsUrl } from "../model/safe-https-url"
import { splitGithubMarkdown } from "../model/github-markdown"
import { useGithubOpenUrl } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

const COMMENT_LIMIT = 8192

function extractPlainText(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node)
  if (Array.isArray(node)) return node.map(extractPlainText).join("")
  if (isValidElement<{ children?: ReactNode }>(node)) {
    return extractPlainText(node.props.children)
  }
  return ""
}

function deploymentStatusClass(href: string, children: ReactNode): string | undefined {
  let host: string
  try {
    host = new URL(href).hostname.toLowerCase()
  } catch {
    return undefined
  }
  if (host !== "vercel.com" && !host.endsWith(".vercel.com")) return undefined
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
              <AgentMarkdown components={components}>{segment.summary}</AgentMarkdown>
            </summary>
            {segment.body ? (
              <div className="gh-md-details-body">
                <AgentMarkdown components={components}>{segment.body}</AgentMarkdown>
              </div>
            ) : null}
          </details>
        ) : (
          <AgentMarkdown key={index} components={components}>
            {segment.text}
          </AgentMarkdown>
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
  const [likedReactions, setLikedReactions] = useState<ReadonlyMap<number, number>>(
    () => new Map(),
  )
  const [likingIds, setLikingIds] = useState<ReadonlySet<number>>(() => new Set())
  const composerRef = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text: draft,
    onText: setDraft,
    field: composerRef,
    isSending: sendingDraft,
  })

  const mountedRef = useRef(true)
  const visitSeqRef = useRef(0)
  const mutationSeqRef = useRef(0)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  useEffect(() => {
    let cancelled = false
    visitSeqRef.current += 1
    const visitToken = visitSeqRef.current
    mutationSeqRef.current += 1
    const startMutationSeq = mutationSeqRef.current
    setDraft("")
    setSendingDraft(false)
    setLikedReactions(new Map())
    setLikingIds(new Set())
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
      if (cancelled || !mountedRef.current || visitSeqRef.current !== visitToken) return
      setLoading(false)
      if (outcome.ok) {
        if (mutationSeqRef.current === startMutationSeq) {
          setComments(outcome.comments)
        }
      } else if (!cached) {
        setError(outcome.sentence)
      }
    })
    return () => {
      cancelled = true
    }
  }, [gateway, item.fullRepo, item.number])

  const isStillActive = (visitToken: number) =>
    mountedRef.current && visitSeqRef.current === visitToken

  const postComment = async (body: string): Promise<boolean> => {
    const trimmed = body.trim()
    if (!trimmed) return false
    if (!gateway?.addComment) {
      openOnGithub(`${item.url}#new_comment_field`)
      return false
    }
    const visitToken = visitSeqRef.current
    setActionError(null)
    const outcome = await gateway.addComment(item.fullRepo, item.number, trimmed)
    if (!isStillActive(visitToken)) return false
    if (outcome.ok) {
      mutationSeqRef.current += 1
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
    if (likingIds.has(comment.id)) return
    const visitToken = visitSeqRef.current
    const existingReactionId = likedReactions.get(comment.id)
    if (existingReactionId !== undefined) {
      if (!gateway.unreactComment || existingReactionId <= 0) return
      mutationSeqRef.current += 1
      setActionError(null)
      setLikingIds((prev) => new Set(prev).add(comment.id))
      setLikedReactions((prev) => {
        const next = new Map(prev)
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
      const outcome = await gateway.unreactComment(
        item.fullRepo,
        item.number,
        comment.id,
        existingReactionId,
      )
      if (!isStillActive(visitToken)) return
      setLikingIds((prev) => {
        const next = new Set(prev)
        next.delete(comment.id)
        return next
      })
      if (!outcome.ok) {
        setLikedReactions((prev) => new Map(prev).set(comment.id, existingReactionId))
        setComments((prev) =>
          prev.map((c) =>
            c.id === comment.id ? { ...c, likesCount: (c.likesCount ?? 0) + 1 } : c,
          ),
        )
        setActionError(outcome.sentence)
      }
      return
    }
    mutationSeqRef.current += 1
    setActionError(null)
    setLikingIds((prev) => new Set(prev).add(comment.id))
    setLikedReactions((prev) => new Map(prev).set(comment.id, 0))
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
    if (!isStillActive(visitToken)) return
    setLikingIds((prev) => {
      const next = new Set(prev)
      next.delete(comment.id)
      return next
    })
    if (outcome.ok) {
      setLikedReactions((prev) => new Map(prev).set(comment.id, outcome.id))
      if (!outcome.created) {
        setComments((prev) =>
          prev.map((c) =>
            c.id === comment.id
              ? { ...c, likesCount: Math.max(0, (c.likesCount ?? 1) - 1) }
              : c,
          ),
        )
      }
    } else {
      setLikedReactions((prev) => {
        const next = new Map(prev)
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
          const likes = comment.likesCount ?? 0
          const liked = likedReactions.has(comment.id)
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
                    aria-label={liked ? "Unlike comment" : "Like comment"}
                    aria-pressed={liked}
                    title={liked ? "Unlike comment" : "Like comment (+1)"}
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
                    aria-label={`Reply to ${comment.author}`}
                    title={`Reply to ${comment.author}`}
                    onClick={() => {
                      const mention = comment.author.endsWith("[bot]")
                        ? ""
                        : `@${comment.author} `
                      if (mention) {
                        setDraft((prev) =>
                          prev.startsWith(mention) ? prev : `${mention}${prev}`,
                        )
                      }
                      composerRef.current?.focus()
                    }}
                  >
                    <Reply />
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
          if (!trimmed || sendingDraft || spoken.isLive) return
          if (trimmed.length > COMMENT_LIMIT) {
            const over = trimmed.length - COMMENT_LIMIT
            setActionError(
              `This comment is ${over} ${over === 1 ? "character" : "characters"} too long.`,
            )
            return
          }
          const visitToken = visitSeqRef.current
          setSendingDraft(true)
          const ok = await postComment(trimmed)
          if (!isStillActive(visitToken)) return
          setSendingDraft(false)
          if (ok) setDraft("")
        }}
      >
        <span className="gh-av">{initialsOf(viewerLogin || item.author)}</span>
        <input
          ref={composerRef}
          value={spoken.shown}
          readOnly={spoken.isLive}
          maxLength={COMMENT_LIMIT}
          placeholder="Leave a comment…"
          aria-label="Leave a comment"
          disabled={sendingDraft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <SpeakButton spoken={spoken} className="gh-act-tool" />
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
          disabled={sendingDraft || spoken.isLive || !draft.trim()}
        >
          <ArrowUp />
        </button>
      </form>
    </section>
  )
}
