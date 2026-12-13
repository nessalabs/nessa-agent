import { useEffect, useState, type ReactNode } from "react"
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
import { useGithubFeedGateway, useGithubOpenUrl } from "./github-issues-context"

function renderInline(text: string): ReactNode[] {
  const tokens: ReactNode[] = []
  const pattern =
    /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^)]+\)|@[A-Za-z0-9-]+(?:\[bot\])?)/g
  let last = 0
  let match: RegExpExecArray | null
  let key = 0
  while ((match = pattern.exec(text)) !== null) {
    if (match.index > last) {
      tokens.push(text.slice(last, match.index))
    }
    const raw = match[0]
    if (raw.startsWith("**") && raw.endsWith("**")) {
      tokens.push(<strong key={key++}>{raw.slice(2, -2)}</strong>)
    } else if (raw.startsWith("`") && raw.endsWith("`")) {
      tokens.push(<code key={key++}>{raw.slice(1, -1)}</code>)
    } else if (raw.startsWith("[")) {
      const linkMatch = /^\[([^\]]+)\]\((https?:\/\/[^)]+)\)$/.exec(raw)
      if (linkMatch) {
        tokens.push(
          <a key={key++} href={linkMatch[2]} target="_blank" rel="noreferrer">
            {linkMatch[1]}
          </a>,
        )
      } else {
        tokens.push(raw)
      }
    } else if (raw.startsWith("@")) {
      tokens.push(
        <span key={key++} className="gh-mention">
          {raw}
        </span>,
      )
    }
    last = pattern.lastIndex
  }
  if (last < text.length) tokens.push(text.slice(last))
  return tokens
}

function CommentMarkdown({ body }: { body: string }) {
  const lines = body.replace(/\r\n/g, "\n").split("\n")
  const blocks: ReactNode[] = []
  let i = 0
  let key = 0

  while (i < lines.length) {
    const line = lines[i] ?? ""
    if (!line.trim()) {
      i++
      continue
    }
    if (line.trim().startsWith("```")) {
      const codeLines: string[] = []
      i++
      while (i < lines.length && !(lines[i] ?? "").trim().startsWith("```")) {
        codeLines.push(lines[i] ?? "")
        i++
      }
      if (i < lines.length) i++
      blocks.push(
        <pre key={key++} className="gh-md-pre">
          <code>{codeLines.join("\n")}</code>
        </pre>,
      )
      continue
    }
    if (/^\s*[-*]\s+/.test(line)) {
      const items: { indent: number; text: string }[] = []
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i] ?? "")) {
        const m = /^(\s*)[-*]\s+(.*)$/.exec(lines[i] ?? "")
        if (m) items.push({ indent: (m[1] ?? "").length, text: m[2] ?? "" })
        i++
      }
      blocks.push(
        <ul key={key++} className="gh-md-list">
          {items.map((item, idx) => (
            <li key={idx} className={item.indent >= 2 ? "nested" : undefined}>
              {renderInline(item.text)}
            </li>
          ))}
        </ul>,
      )
      continue
    }
    const para: string[] = []
    while (i < lines.length) {
      const current = lines[i] ?? ""
      if (
        !current.trim() ||
        /^\s*[-*]\s+/.test(current) ||
        current.trim().startsWith("```")
      )
        break
      para.push(current)
      i++
    }
    blocks.push(
      <p key={key++} className="gh-md-p">
        {renderInline(para.join(" "))}
      </p>,
    )
  }

  return <div className="gh-act-body">{blocks}</div>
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
    setLoading(true)
    setError(null)
    void gateway.readComments(item.fullRepo, item.number).then((outcome) => {
      if (cancelled) return
      setLoading(false)
      if (outcome.ok) {
        setComments(outcome.comments)
      } else {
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

              <CommentMarkdown body={comment.body} />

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
