import { useEffect, useRef, useState, useSyncExternalStore, type RefObject } from "react"
import { useClock } from "../../../../clock"
import { ArrowUp, MessageSquare, Sparkle, X } from "lucide-react"

export interface ArtifactComment {
  readonly id: string
  readonly author: string
  readonly agent?: boolean
  readonly at: string
  readonly quote?: string
  readonly text: string
  readonly replies: readonly Omit<ArtifactComment, "replies" | "quote">[]
}

const threads = new Map<string, ArtifactComment[]>([
  [
    "nessa-secrets-without-a-passphrase.md",
    [
      {
        id: "c1",
        author: "Saurav",
        at: "11:32 AM",
        quote: "Headless hosts.",
        text: "Could the broker read a TPM-sealed key here instead of the file?",
        replies: [
          {
            id: "c1r1",
            author: "",
            agent: true,
            at: "11:34 AM",
            text: "Yes, where the host has a TPM. Without one it stays a file key, and the plan says so under Open questions.",
          },
        ],
      },
    ],
  ],
])
const listeners = new Set<() => void>()
let revision = 0

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useArtifactComments(name: string): readonly ArtifactComment[] {
  useSyncExternalStore(subscribe, () => revision)
  return threads.get(name) ?? []
}

function addComment(
  name: string,
  comment: Omit<ArtifactComment, "id" | "at" | "replies">,
  now: number,
  replyTo?: string,
) {
  const list = [...(threads.get(name) ?? [])]
  const at = new Date(now).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })
  const id = `c${now}-${list.length}`
  if (replyTo) {
    const index = list.findIndex((thread) => thread.id === replyTo)
    const thread = list[index]
    if (thread)
      list[index] = {
        ...thread,
        replies: [
          ...thread.replies,
          { id, at, author: comment.author, text: comment.text },
        ],
      }
  } else list.push({ ...comment, id, at, replies: [] })
  threads.set(name, list)
  revision += 1
  for (const listener of listeners) listener()
}

export interface CommentDraft {
  readonly quote?: string
  readonly ask?: boolean
}

export function CommentsRail({
  name,
  agent,
  draft,
  onClose,
}: {
  name: string
  agent: string
  draft: CommentDraft | undefined
  onClose: () => void
}) {
  const comments = useArtifactComments(name)
  const now = useClock()
  const [text, setText] = useState("")
  const [quote, setQuote] = useState(draft?.quote)
  const [ask, setAsk] = useState(draft?.ask ?? false)
  const [replyTo, setReplyTo] = useState<ArtifactComment>()
  const field = useRef<HTMLTextAreaElement>(null)
  useEffect(() => {
    if (!draft) return
    setQuote(draft.quote)
    setAsk(draft.ask ?? false)
    setReplyTo(undefined)
    field.current?.focus()
  }, [draft])
  const send = () => {
    const body = text.trim()
    if (!body) return
    addComment(
      name,
      { author: "Saurav", text: body, ...(quote ? { quote } : {}) },
      now(),
      replyTo?.id,
    )
    if (ask && !replyTo)
      setTimeout(() => {
        const last = (threads.get(name) ?? []).at(-1)
        if (last)
          addComment(
            name,
            {
              author: agent,
              agent: true,
              text: "On it. I'll change the doc and reply here when it's done.",
            },
            now(),
            last.id,
          )
      }, 900)
    setText("")
    setQuote(undefined)
    setReplyTo(undefined)
  }
  return (
    <aside className="artifact-comments" aria-label="Comments">
      <header className="artifact-comments-header">
        <span>Comments</span>
        <button
          type="button"
          className="artifact-icon-button"
          aria-label="Close comments"
          onClick={onClose}
        >
          <X />
        </button>
      </header>
      <div className="artifact-comments-list">
        {comments.length === 0 ? (
          <p className="artifact-comments-empty">Select text to comment on it.</p>
        ) : (
          comments.map((thread) => (
            <article
              key={thread.id}
              className="artifact-thread"
              data-active={replyTo?.id === thread.id || undefined}
            >
              {thread.quote ? (
                <blockquote className="artifact-thread-quote">{thread.quote}</blockquote>
              ) : null}
              <CommentBody comment={thread} agent={agent} />
              {thread.replies.map((reply) => (
                <CommentBody key={reply.id} comment={reply} agent={agent} />
              ))}
              <button
                type="button"
                className="artifact-thread-reply"
                onClick={() => {
                  setReplyTo(thread)
                  setQuote(undefined)
                  field.current?.focus()
                }}
              >
                Reply
              </button>
            </article>
          ))
        )}
      </div>
      <form
        className="artifact-comment-composer"
        onSubmit={(event) => {
          event.preventDefault()
          send()
        }}
      >
        {quote || replyTo ? (
          <div className="artifact-composer-context">
            <span>{replyTo ? `Replying to ${replyTo.author}` : quote}</span>
            <button
              type="button"
              aria-label="Clear"
              onClick={() => {
                setQuote(undefined)
                setReplyTo(undefined)
              }}
            >
              <X />
            </button>
          </div>
        ) : null}
        <textarea
          ref={field}
          rows={2}
          aria-label="Comment"
          placeholder={
            replyTo ? "Reply…" : ask ? `Ask ${agent} to change this…` : "Add a comment…"
          }
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
              event.preventDefault()
              send()
            }
          }}
        />
        <div className="artifact-composer-row">
          {replyTo ? null : (
            <button
              type="button"
              className="artifact-ask-chip"
              aria-pressed={ask}
              onClick={() => setAsk(!ask)}
            >
              <Sparkle />
              {ask ? `${agent} will act on it` : `Send to ${agent}`}
            </button>
          )}
          <span className="artifact-pane-spacer" />
          <button
            type="submit"
            className="artifact-send"
            aria-label="Send"
            disabled={!text.trim()}
          >
            <ArrowUp />
          </button>
        </div>
      </form>
    </aside>
  )
}

function CommentBody({
  comment,
  agent,
}: {
  comment: Omit<ArtifactComment, "replies" | "quote">
  agent: string
}) {
  return (
    <div className="artifact-comment">
      <div className="artifact-comment-by">
        <span
          className="artifact-avatar"
          data-agent={comment.agent || undefined}
          aria-hidden="true"
        >
          {comment.agent ? <Sparkle /> : comment.author.slice(0, 1)}
        </span>
        <strong>{comment.author || agent}</strong>
        <time>{comment.at}</time>
      </div>
      <p>{comment.text}</p>
    </div>
  )
}

export function SelectionActions({
  surface,
  agent,
  onComment,
}: {
  surface: RefObject<HTMLElement | null>
  agent: string
  onComment: (draft: CommentDraft) => void
}) {
  const [place, setPlace] = useState<{ quote: string; left: number; top: number }>()
  useEffect(() => {
    const root = surface.current
    if (!root) return
    const locate = () => {
      const selection = root.ownerDocument.getSelection()
      if (
        !selection?.rangeCount ||
        selection.isCollapsed ||
        !root.contains(selection.anchorNode)
      ) {
        setPlace(undefined)
        return
      }
      const quote = selection.toString().trim()
      if (!quote) return setPlace(undefined)
      const range = selection.getRangeAt(0).getBoundingClientRect()
      const box = root.getBoundingClientRect()
      setPlace({
        quote,
        left: range.left + range.width / 2 - box.left,
        top: range.top - box.top + root.scrollTop,
      })
    }
    const clear = (event: Event) => {
      if ((event.target as Element | null)?.closest?.(".artifact-selection-actions"))
        return
      setPlace(undefined)
    }
    root.addEventListener("pointerup", locate)
    root.addEventListener("keyup", locate)
    root.addEventListener("pointerdown", clear)
    return () => {
      root.removeEventListener("pointerup", locate)
      root.removeEventListener("keyup", locate)
      root.removeEventListener("pointerdown", clear)
    }
  }, [surface])
  if (!place) return null
  return (
    <div
      className="artifact-selection-actions"
      style={{ left: place.left, top: place.top }}
      onPointerDown={(event) => event.stopPropagation()}
    >
      <button
        type="button"
        onClick={() => {
          onComment({ quote: place.quote })
          setPlace(undefined)
        }}
      >
        <MessageSquare />
        Comment
      </button>
      <span aria-hidden="true" />
      <button
        type="button"
        onClick={() => {
          onComment({ quote: place.quote, ask: true })
          setPlace(undefined)
        }}
      >
        <Sparkle />
        Ask {agent}
      </button>
    </div>
  )
}
