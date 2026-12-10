import {
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type CSSProperties,
  type RefObject,
} from "react"
import { useClock } from "../../../../clock"
import { ArrowUp, MessageSquare, Sparkle, X } from "lucide-react"
import { ResizeEdge } from "../../../ui/resize-edge"

const railDefault = 320
const railMin = 280
let railWidth = railDefault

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
  readonly thread?: string
}

export function CommentsRail({
  name,
  agent,
  draft,
  active,
  onHover,
  onQuote,
  onClose,
  quotable = true,
}: {
  quotable?: boolean
  name: string
  agent: string
  draft: CommentDraft | undefined
  active: string | undefined
  onHover: (thread?: string) => void
  onQuote: (quote?: string) => void
  onClose: () => void
}) {
  const comments = useArtifactComments(name)
  const now = useClock()
  const [text, setText] = useState("")
  const [quote, setQuote] = useState(draft?.quote)
  const [ask, setAsk] = useState(draft?.ask ?? false)
  const [replyTo, setReplyTo] = useState<ArtifactComment>()
  const field = useRef<HTMLTextAreaElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const rail = useRef<HTMLElement>(null)
  const [width, setWidth] = useState(railWidth)
  const drag = useRef({ from: width, max: 640 })
  const resize = (next: number) => {
    railWidth = next
    setWidth(next)
  }
  const focused = active
  useEffect(() => {
    onQuote(quote)
  }, [quote, onQuote])
  useEffect(() => () => onQuote(undefined), [onQuote])
  useEffect(() => {
    if (!focused) return
    list.current
      ?.querySelector(`[data-thread="${CSS.escape(focused)}"]`)
      ?.scrollIntoView({ block: "nearest", behavior: "smooth" })
  }, [focused])
  useEffect(() => {
    if (!draft || draft.thread) return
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
    <>
      <ResizeEdge
        label="Resize comments"
        className="artifact-comments-edge"
        value={{ now: width, min: railMin, max: drag.current.max }}
        onStart={() => {
          const room = rail.current?.parentElement?.getBoundingClientRect().width ?? 1280
          drag.current = { from: width, max: Math.max(railMin, room / 2) }
        }}
        onMove={(delta) =>
          resize(Math.min(drag.current.max, Math.max(railMin, drag.current.from - delta)))
        }
        onReset={() => resize(railDefault)}
      />
      <aside
        ref={rail}
        className="artifact-comments"
        aria-label="Comments"
        style={{ "--artifact-comments-width": `${width}px` } as CSSProperties}
      >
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
        <div className="artifact-comments-list" ref={list}>
          {comments.length === 0 ? (
            <p className="artifact-comments-empty">
              {quotable
                ? "Select text to comment on it."
                : "Ask the agent to change this page."}
            </p>
          ) : (
            comments.map((thread) => (
              <article
                key={thread.id}
                className="artifact-thread"
                data-thread={thread.id}
                onPointerEnter={() => onHover(thread.id)}
                onPointerLeave={() => onHover(undefined)}
                data-active={
                  replyTo?.id === thread.id || focused === thread.id || undefined
                }
              >
                {thread.quote ? (
                  <blockquote className="artifact-thread-quote">
                    {thread.quote}
                  </blockquote>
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
              replyTo
                ? "Reply…"
                : ask
                  ? "Ask the agent to change this…"
                  : "Add a comment…"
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
                Ask agent
              </button>
            )}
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
    </>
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
  onComment,
}: {
  surface: RefObject<HTMLElement | null>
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
        Ask agent
      </button>
    </div>
  )
}

const restingHighlight = "artifact-comment"
const strongHighlight = "artifact-comment-active"

export function useCommentHighlights(
  surface: RefObject<HTMLElement | null>,
  comments: readonly ArtifactComment[],
  marked: { readonly active: string | undefined; readonly pending: string | undefined },
  on: {
    readonly open: (thread: string) => void
    readonly hover: (thread?: string) => void
  },
) {
  const ranges = useRef(new Map<string, Range[]>())
  const handlers = useRef(on)
  handlers.current = on
  const { active, pending } = marked
  useEffect(() => {
    const root = surface.current
    if (!root || typeof CSS === "undefined" || !("highlights" in CSS)) return
    const paint = () => {
      const content = root.querySelector(".nessa-document-content")
      const found = new Map<string, Range[]>()
      if (content)
        for (const thread of comments)
          if (thread.quote) found.set(thread.id, findText(content, thread.quote))
      ranges.current = found
      const resting = [...found.entries()]
        .filter(([id]) => id !== active)
        .flatMap(([, list]) => list)
      const strong = [
        ...(active ? (found.get(active) ?? []) : []),
        ...(pending && content ? findText(content, pending).slice(0, 1) : []),
      ]
      CSS.highlights.set(restingHighlight, new Highlight(...resting))
      CSS.highlights.set(strongHighlight, new Highlight(...strong))
    }
    paint()
    const observer = new MutationObserver(paint)
    observer.observe(root, { subtree: true, childList: true, characterData: true })
    return () => {
      observer.disconnect()
      CSS.highlights.delete(restingHighlight)
      CSS.highlights.delete(strongHighlight)
    }
  }, [surface, comments, active, pending])
  useEffect(() => {
    const root = surface.current
    if (!root) return
    let hovered: string | undefined
    const threadAt = (event: PointerEvent) =>
      [...ranges.current.entries()].find(([, list]) =>
        list.some((range) =>
          [...range.getClientRects()].some(
            (rect) =>
              event.clientX >= rect.left &&
              event.clientX <= rect.right &&
              event.clientY >= rect.top &&
              event.clientY <= rect.bottom,
          ),
        ),
      )?.[0]
    const move = (event: PointerEvent) => {
      const thread = threadAt(event)
      root.toggleAttribute("data-comment-hover", thread !== undefined)
      if (thread === hovered) return
      hovered = thread
      handlers.current.hover(thread)
    }
    const leave = () => {
      root.removeAttribute("data-comment-hover")
      if (hovered === undefined) return
      hovered = undefined
      handlers.current.hover(undefined)
    }
    const up = (event: PointerEvent) => {
      if (root.ownerDocument.getSelection()?.isCollapsed === false) return
      const thread = threadAt(event)
      if (thread) handlers.current.open(thread)
    }
    root.addEventListener("pointermove", move)
    root.addEventListener("pointerleave", leave)
    root.addEventListener("pointerup", up)
    return () => {
      root.removeEventListener("pointermove", move)
      root.removeEventListener("pointerleave", leave)
      root.removeEventListener("pointerup", up)
    }
  }, [surface])
}

function findText(root: Element, quote: string): Range[] {
  const walker = root.ownerDocument.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  const nodes: { node: Text; start: number }[] = []
  let text = ""
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    nodes.push({ node: node as Text, start: text.length })
    text += node.nodeValue ?? ""
  }
  const at = (offset: number, end: boolean) => {
    let found: { node: Text; start: number } | undefined
    for (const entry of nodes)
      if (end ? entry.start < offset : entry.start <= offset) found = entry
    return found ? { node: found.node, offset: offset - found.start } : undefined
  }
  const found: Range[] = []
  for (
    let index = text.indexOf(quote);
    index >= 0 && quote;
    index = text.indexOf(quote, index + quote.length)
  ) {
    const start = at(index, false)
    const end = at(index + quote.length, true)
    if (!start || !end) continue
    const range = root.ownerDocument.createRange()
    range.setStart(start.node, start.offset)
    range.setEnd(end.node, end.offset)
    found.push(range)
  }
  return found
}
