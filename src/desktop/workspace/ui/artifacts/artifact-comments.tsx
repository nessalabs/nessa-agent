import { useEffect, useRef, useState, type CSSProperties, type RefObject } from "react"
import { ArrowUp, MessageSquare, Sparkle, X } from "lucide-react"
import { artifactBounds } from "@nessa/client/internal"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { ResizeEdge } from "../../../ui/resize-edge"
import { selectionPlace } from "../../../../conversation"
import { WorkingWords } from "../chrome/working-words"
import { artifactWriterName } from "../../model/artifact-writer"
import {
  artifactCommentsWidth,
  artifactCommentsWidths,
} from "../../adapters/storage/artifact-preferences"
import {
  commentTextOf,
  type ArtifactAnchor,
  type ArtifactAuthor,
  type ArtifactComment,
  type ArtifactRefusal,
  type ArtifactThreadEdit,
} from "../../model/artifacts"
import type { ThreadAskShown } from "../../model/artifact-thread-asks"
import type { PendingComment } from "../../model/artifact-comment-pending"

export interface CommentDraft {
  readonly quote?: string
  readonly anchor?: ArtifactAnchor
  readonly version?: number
  readonly unsaved?: boolean
  readonly ask?: boolean
  readonly thread?: string
}

export interface CommentPost {
  readonly text: string
  readonly anchor?: ArtifactAnchor
  readonly version?: number
  readonly unsaved?: boolean
  readonly quote?: string
  readonly ask: boolean
  readonly replyTo?: string
}

export function CommentsRail({
  comments,
  agent,
  draft,
  edits,
  asks,
  active,
  onHover,
  onQuote,
  onClose,
  onUnsent,
  onPost,
  onNotSent,
  onResolve,
  quotable,
  offered,
  asksOffered,
  pending,
  resolveRefusal,
}: {
  comments: readonly ArtifactComment[]
  pending: readonly PendingComment[]
  resolveRefusal?: ArtifactRefusal | undefined
  agent: string
  draft: CommentDraft | undefined
  edits: readonly ArtifactThreadEdit[]
  asks: ReadonlyMap<string, ThreadAskShown>
  active: string | undefined
  onHover: (thread?: string) => void
  onQuote: (quote?: string) => void
  onClose: () => void
  onUnsent: (unsent: boolean) => void
  onPost: (post: CommentPost) => Promise<ArtifactRefusal | undefined>
  onNotSent: (words: string, refusal: ArtifactRefusal) => void
  onResolve: (commentId: string, resolved: boolean) => void
  quotable: boolean
  offered: boolean
  asksOffered: boolean
}) {
  const [text, setText] = useState("")
  const [context, setContext] = useState<CommentDraft | undefined>(draft)
  const [askChosen, setAsk] = useState(draft?.ask ?? false)
  const ask = askChosen && asksOffered
  const [replyTo, setReplyTo] = useState<ArtifactComment>()
  const [refused, setRefused] = useState<ArtifactRefusal>()
  const [sending, setSending] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const write = (typed: string) => {
    if (asksOffered && !ask && namesAgent(typed, agent) && !namesAgent(text, agent))
      setAsk(true)
    setText(typed)
  }
  const spoken = useSpokenBox({
    name: "a comment",
    text,
    onText: write,
    field,
    isSending: sending,
  })
  const unsent = text.trim() !== "" || sending || spoken.isLive
  useEffect(() => {
    onUnsent(unsent)
  }, [unsent, onUnsent])
  const list = useRef<HTMLDivElement>(null)
  const rail = useRef<HTMLElement>(null)
  const [width, setWidth] = artifactCommentsWidth.usePreference()
  const drag = useRef({ from: width, max: 640 })
  const quote = context?.quote
  useEffect(() => {
    onQuote(quote)
  }, [quote, onQuote])
  useEffect(() => () => onQuote(undefined), [onQuote])
  const activeListed =
    active !== undefined && comments.some((thread) => thread.commentId === active)
  useEffect(() => {
    if (!active || !activeListed) return
    list.current
      ?.querySelector(`[data-thread="${CSS.escape(active)}"]`)
      ?.scrollIntoView({ block: "nearest", behavior: "smooth" })
  }, [active, activeListed])
  useEffect(() => {
    if (!draft || draft.thread) return
    setContext(draft)
    setAsk(draft.ask ?? false)
    setReplyTo(undefined)
    setRefused(undefined)
    field.current?.focus()
  }, [draft])
  useEffect(() => () => onUnsent(false), [onUnsent])
  const shown = threadsShown(comments, draft?.thread)
  const newThreads = pending.filter((row) => row.replyTo === undefined)
  const repliesTo = (commentId: string) =>
    pending.filter((row) => row.replyTo === commentId)
  const composed = useRef({ text, context, replyTo })
  composed.current = { text, context, replyTo }
  const send = async () => {
    if (sending) return
    const checked = commentTextOf(text, artifactBounds)
    if ("refused" in checked) {
      setRefused(checked.refused)
      return
    }
    const typed = text
    setSending(true)
    setRefused(undefined)
    setText("")
    const refusal = await onPost({
      text: checked.text,
      ask,
      ...(replyTo ? { replyTo: replyTo.commentId } : {}),
      ...(context?.anchor && !replyTo ? { anchor: context.anchor } : {}),
      ...(context?.version !== undefined && !replyTo ? { version: context.version } : {}),
      ...(context?.unsaved && !replyTo ? { unsaved: true } : {}),
      ...(context?.quote && !replyTo ? { quote: context.quote } : {}),
    })
    setSending(false)
    const now = composed.current
    const isSame = now.context === context && now.replyTo === replyTo
    if (refusal) {
      if (rail.current && isSame && now.text === "") {
        setText(typed)
        setRefused(refusal)
      } else onNotSent(typed, refusal)
      return
    }
    if (!isSame) return
    setContext(undefined)
    setReplyTo(undefined)
    setAsk(false)
  }
  return (
    <>
      <ResizeEdge
        label="Resize comments"
        className="artifact-comments-edge"
        value={{ now: width, min: artifactCommentsWidths.min, max: drag.current.max }}
        onStart={() => {
          const room = rail.current?.parentElement?.getBoundingClientRect().width ?? 1280
          drag.current = {
            from: width,
            max: Math.max(artifactCommentsWidths.min, room / 2),
          }
        }}
        onMove={(delta) =>
          setWidth(
            Math.round(
              Math.min(
                drag.current.max,
                Math.max(artifactCommentsWidths.min, drag.current.from - delta),
              ),
            ),
          )
        }
        onReset={() => setWidth(artifactCommentsWidths.first)}
      />
      <aside
        ref={rail}
        className="artifact-rail artifact-comments"
        data-cover="artifact-rail"
        aria-label="Comments"
        style={{ "--artifact-rail-width": `${width}px` } as CSSProperties}
      >
        <header className="artifact-rail-header">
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
          {!offered ? (
            <p className="artifact-comments-empty">
              Comments are not available here yet.
            </p>
          ) : shown.length === 0 && newThreads.length === 0 ? (
            <p className="artifact-comments-empty">
              {quotable
                ? "Select text to comment on it."
                : asksOffered
                  ? "Ask the agent to change this page."
                  : "No comments yet."}
            </p>
          ) : (
            <>
              {shown.map((thread) => (
                <article
                  key={thread.commentId}
                  className="artifact-thread"
                  data-thread={thread.commentId}
                  data-outdated={thread.outdated || undefined}
                  onPointerEnter={() => onHover(thread.commentId)}
                  onPointerLeave={() => onHover(undefined)}
                  data-active={
                    replyTo?.commentId === thread.commentId ||
                    active === thread.commentId ||
                    undefined
                  }
                >
                  {thread.anchor ? (
                    <blockquote className="artifact-thread-quote">
                      {thread.anchor.quote}
                    </blockquote>
                  ) : null}
                  <CommentBody
                    author={thread.author}
                    at={thread.createdAt}
                    text={thread.text}
                    agent={agent}
                  />
                  {thread.replies.map((reply) => (
                    <CommentBody
                      key={reply.replyId}
                      author={reply.author}
                      at={reply.createdAt}
                      text={reply.text}
                      agent={agent}
                    />
                  ))}
                  {repliesTo(thread.commentId).map((row) => (
                    <PendingBody key={row.requestId} text={row.text} agent={agent} />
                  ))}
                  {edits
                    .filter((edit) => edit.commentId === thread.commentId)
                    .map((edit) => (
                      <p key={edit.version} className="artifact-thread-note">
                        Edited · v{edit.version}
                      </p>
                    ))}
                  {asks.get(thread.commentId) === "working" ? (
                    <p className="artifact-thread-note" role="status">
                      <WorkingWords working settled>
                        {agent} is working…
                      </WorkingWords>
                    </p>
                  ) : asks.get(thread.commentId) === "no-reply" ? (
                    <p className="artifact-thread-note">No reply</p>
                  ) : null}
                  <div className="artifact-thread-actions">
                    <button
                      type="button"
                      className="artifact-thread-reply"
                      onClick={() => {
                        setReplyTo(thread)
                        setContext(undefined)
                        setAsk(false)
                        field.current?.focus()
                      }}
                    >
                      Reply
                    </button>
                    <button
                      type="button"
                      className="artifact-thread-reply"
                      onClick={() => onResolve(thread.commentId, !thread.resolved)}
                    >
                      {thread.resolved ? "Reopen" : "Resolve"}
                    </button>
                  </div>
                </article>
              ))}
              {newThreads.map((row) => (
                <article
                  key={row.requestId}
                  className="artifact-thread"
                  data-pending="true"
                >
                  {row.quote ? (
                    <blockquote className="artifact-thread-quote">{row.quote}</blockquote>
                  ) : null}
                  <PendingBody text={row.text} agent={agent} />
                </article>
              ))}
            </>
          )}
        </div>
        {offered ? (
          <form
            className="artifact-comment-composer"
            onSubmit={(event) => {
              event.preventDefault()
              void send()
            }}
          >
            {quote || replyTo ? (
              <div className="artifact-composer-context">
                <span>
                  {replyTo
                    ? `Replying to ${artifactWriterName(replyTo.author, agent)}`
                    : quote}
                </span>
                <button
                  type="button"
                  aria-label="Clear"
                  onClick={() => {
                    setContext(undefined)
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
                ask
                  ? "Ask the agent to change this…"
                  : replyTo
                    ? "Reply…"
                    : "Add a comment…"
              }
              value={spoken.shown}
              readOnly={spoken.isLive}
              onChange={(event) => write(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                  event.preventDefault()
                  void send()
                }
              }}
            />
            <div className="artifact-composer-row">
              {asksOffered ? (
                <button
                  type="button"
                  className="artifact-ask-chip"
                  aria-pressed={ask}
                  onClick={() => setAsk(!ask)}
                >
                  <Sparkle />
                  Ask agent
                </button>
              ) : null}
              <SpeakButton spoken={spoken} className="artifact-speak" />
              <button
                type="submit"
                className="artifact-send"
                aria-label="Send"
                disabled={sending || spoken.isLive}
                data-empty={spoken.shown.trim() === "" || undefined}
              >
                <ArrowUp />
              </button>
            </div>
          </form>
        ) : null}
        {(refused ?? resolveRefusal) ? (
          <p className="artifact-composer-refused" role="status">
            {refusalWords(refused ?? resolveRefusal ?? "unavailable")}
          </p>
        ) : null}
      </aside>
    </>
  )
}

export function refusalWords(refusal: ArtifactRefusal): string {
  switch (refusal) {
    case "rate-limited":
      return "Too many comments at once. Try again in a minute."
    case "comment-target-gone":
    case "not-found":
      return "This was deleted."
    case "quota":
      return "This has as many comments as it can hold."
    case "blank-text":
      return "Write something first."
    case "text-too-long":
      return "This is too long to send. Shorten it."
    case "text-not-allowed":
      return "This text has a character that can’t be sent."
    case "version-cap":
      return "This document has as many versions as it can hold."
    case "quote-changed":
      return "The text you selected has changed. Select it again."
    case "quote-not-found":
      return "Nessa can’t tell which part of the document you mean. Select a different part."
    case "not-saved-yet":
      return "This text isn’t saved yet. Try again in a few minutes."
    case "unavailable":
      return "Not available here yet."
    default:
      return "Not sent. Try again."
  }
}

export function threadsShown(
  comments: readonly ArtifactComment[],
  opened: string | undefined,
): readonly ArtifactComment[] {
  return comments.filter((thread) => !thread.resolved || thread.commentId === opened)
}

export function namesAgent(text: string, agent: string): boolean {
  const plain = (name: string) => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "")
  const names = new Set(["agent", plain(agent)])
  for (const [, name] of text.matchAll(/(?:^|\s)@([^\s@]+)/gu))
    if (name && names.has(plain(name))) return true
  return false
}

function PendingBody({ text, agent }: { text: string; agent: string }) {
  return <CommentBody author={{ kind: "person", person: "" }} text={text} agent={agent} />
}

function CommentBody({
  author,
  at,
  text,
  agent,
}: {
  author: ArtifactAuthor
  at?: number
  text: string
  agent: string
}) {
  const name = artifactWriterName(author, agent)
  return (
    <div className="artifact-comment" data-sending={at === undefined ? "" : undefined}>
      <div className="artifact-comment-by">
        <span
          className="artifact-avatar"
          data-agent={author.kind === "agent" || undefined}
          aria-hidden="true"
        >
          {author.kind === "agent" ? <Sparkle /> : name.slice(0, 1)}
        </span>
        <strong title={name}>{name}</strong>
        {at === undefined ? (
          <span className="artifact-comment-sending">Sending…</span>
        ) : (
          <time>
            {new Date(at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}
          </time>
        )}
      </div>
      <p>{text}</p>
    </div>
  )
}

const SELECTION_ACTIONS_PILL = { roomAbove: 48, halfWidth: 110 }

export function SelectionActions({
  surface,
  onComment,
  asksOffered,
}: {
  surface: RefObject<HTMLElement | null>
  onComment: (draft: CommentDraft) => void
  asksOffered: boolean
}) {
  const [place, setPlace] = useState<{
    quote: string
    left: number
    top: number
    below: boolean
  }>()
  const shown = useRef(false)
  shown.current = place !== undefined
  useEffect(() => {
    const root = surface.current
    if (!root) return
    let frame: number | undefined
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
      const rangeRect = selection.getRangeAt(0).getBoundingClientRect()
      const rootRect = root.getBoundingClientRect()
      if (
        rootRect.height > 0 &&
        (rangeRect.bottom <= rootRect.top || rangeRect.top >= rootRect.bottom)
      ) {
        setPlace(undefined)
        return
      }
      const next = {
        quote,
        ...selectionPlace(rangeRect, rootRect, root.scrollTop, SELECTION_ACTIONS_PILL),
      }
      setPlace((before) =>
        before &&
        before.quote === next.quote &&
        before.left === next.left &&
        before.top === next.top &&
        before.below === next.below
          ? before
          : next,
      )
    }
    const scheduleLocate = () => {
      if (!shown.current || frame !== undefined) return
      frame = requestAnimationFrame(() => {
        frame = undefined
        if (shown.current) locate()
      })
    }
    const onMutation = (records: MutationRecord[]) => {
      if (!shown.current) return
      const ignored = records.every((record) => {
        const node = record.target
        const element = node instanceof Element ? node : node.parentElement
        return Boolean(
          element?.closest(".nessa-live-carets, .artifact-selection-actions"),
        )
      })
      if (!ignored) scheduleLocate()
    }
    const clear = (event: Event) => {
      if ((event.target as Element | null)?.closest?.(".artifact-selection-actions"))
        return
      setPlace(undefined)
    }
    const doc = root.ownerDocument
    const view = doc.defaultView
    const mutationObserver = new MutationObserver(onMutation)
    mutationObserver.observe(root, {
      subtree: true,
      childList: true,
      characterData: true,
    })
    const resizeObserver =
      typeof ResizeObserver === "undefined"
        ? undefined
        : new ResizeObserver(scheduleLocate)
    resizeObserver?.observe(root)
    doc.addEventListener("pointerup", locate)
    root.addEventListener("keyup", locate)
    root.addEventListener("pointerdown", clear)
    root.addEventListener("scroll", scheduleLocate, { passive: true })
    view?.addEventListener("resize", scheduleLocate)
    return () => {
      if (frame !== undefined) cancelAnimationFrame(frame)
      mutationObserver.disconnect()
      resizeObserver?.disconnect()
      doc.removeEventListener("pointerup", locate)
      root.removeEventListener("keyup", locate)
      root.removeEventListener("pointerdown", clear)
      root.removeEventListener("scroll", scheduleLocate)
      view?.removeEventListener("resize", scheduleLocate)
    }
  }, [surface])
  if (!place) return null
  return (
    <div
      className="artifact-selection-actions"
      data-below={place.below || undefined}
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
      {asksOffered ? (
        <>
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
        </>
      ) : null}
    </div>
  )
}

const restingHighlight = "artifact-comment"
const strongHighlight = "artifact-comment-active"

interface InstanceHighlights {
  readonly resting: readonly Range[]
  readonly strong: readonly Range[]
}

const mountedHighlights = new Map<symbol, InstanceHighlights>()

function syncHighlights() {
  if (typeof CSS === "undefined" || !("highlights" in CSS)) return
  const resting: Range[] = []
  const strong: Range[] = []
  for (const entry of mountedHighlights.values()) {
    resting.push(...entry.resting)
    strong.push(...entry.strong)
  }
  if (resting.length > 0) CSS.highlights.set(restingHighlight, new Highlight(...resting))
  else CSS.highlights.delete(restingHighlight)
  if (strong.length > 0) CSS.highlights.set(strongHighlight, new Highlight(...strong))
  else CSS.highlights.delete(strongHighlight)
}

export function useCommentHighlights(
  surface: RefObject<HTMLElement | null>,
  hit: RefObject<((x: number, y: number) => boolean) | undefined>,
  comments: readonly ArtifactComment[],
  rangesOf: (comment: ArtifactComment) => readonly Range[],
  marked: { readonly active: string | undefined; readonly pending: string | undefined },
  on: {
    readonly open: (thread: string) => void
    readonly hover: (thread?: string) => void
  },
) {
  const ranges = useRef(new Map<string, readonly Range[]>())
  const handlers = useRef(on)
  handlers.current = on
  const { active, pending } = marked
  useEffect(() => {
    const root = surface.current
    if (!root || typeof CSS === "undefined" || !("highlights" in CSS)) return
    const instance = Symbol("artifact-comment-highlights")
    const paint = () => {
      const content = root.querySelector(".nessa-document-content")
      const found = new Map<string, readonly Range[]>()
      for (const thread of comments)
        if (thread.anchor && !thread.resolved && !thread.outdated)
          found.set(thread.commentId, rangesOf(thread))
      ranges.current = found
      const resting = [...found.entries()]
        .filter(([id]) => id !== active)
        .flatMap(([, list]) => list)
      const strong = [
        ...(active ? (found.get(active) ?? []) : []),
        ...(pending && content ? findText(content, pending).slice(0, 1) : []),
      ]
      mountedHighlights.set(instance, { resting, strong })
      syncHighlights()
    }
    let frame: number | undefined
    const schedulePaint = (records: MutationRecord[]) => {
      const onlyCarets = records.every((record) => {
        const node = record.target
        const element = node instanceof Element ? node : node.parentElement
        return element?.closest(".nessa-live-carets") !== null
      })
      if (onlyCarets) return
      if (frame !== undefined) return
      frame = requestAnimationFrame(() => {
        frame = undefined
        paint()
      })
    }
    paint()
    const observer = new MutationObserver(schedulePaint)
    observer.observe(root, { subtree: true, childList: true, characterData: true })
    return () => {
      if (frame !== undefined) cancelAnimationFrame(frame)
      observer.disconnect()
      mountedHighlights.delete(instance)
      syncHighlights()
    }
  }, [surface, comments, rangesOf, active, pending])
  useEffect(() => {
    const root = surface.current
    if (!root) return
    let hovered: string | undefined
    const inside = (x: number, y: number) => {
      const box = root.getBoundingClientRect()
      return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom
    }
    const threadAtPoint = (x: number, y: number) =>
      ranges.current.size > 0 && inside(x, y) ? findThread(x, y) : undefined
    const findThread = (x: number, y: number) =>
      [...ranges.current.entries()].find(([, list]) =>
        list.some((range) =>
          [...range.getClientRects()].some(
            (rect) =>
              x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom,
          ),
        ),
      )?.[0]
    const threadAt = (event: PointerEvent) => threadAtPoint(event.clientX, event.clientY)
    hit.current = (x, y) => threadAtPoint(x, y) !== undefined
    const move = (event: PointerEvent) => {
      if (ranges.current.size === 0 && hovered === undefined) return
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
      hit.current = undefined
    }
  }, [surface, hit])
}

export function findText(root: Element, quote: string): Range[] {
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
