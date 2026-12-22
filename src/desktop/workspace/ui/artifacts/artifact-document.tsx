import { artifactBounds } from "@nessa/client"
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import {
  Copy,
  Download,
  List,
  MessageSquare,
  PenLine,
  Share,
  Sparkle,
} from "lucide-react"
import { DocumentEditor } from "@nessa-ui/react/lazy/document-editor"
import type { DocumentEditorHandle } from "@nessa-ui/react/document-editor"
import { DocumentToolButton } from "@nessa-ui/react/document-editor/tool-button"
import { Button } from "@nessa-ui/react/button"
import { Tooltip } from "@nessa-ui/react/tooltip"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@nessa-ui/react/dropdown-menu"
import { hasNativeHost, writeClipboardText } from "../../../../host"
import { useSaveHeldFile } from "../../../../conversation"
import { previewLink } from "../../adapters/store/link-commands"
import { pagesOpenHere } from "../link-preview/use-link-clicks"
import { openInBrowser } from "../../../settings/adapters/boat-gateway"
import { closeView, sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { threadAsksShown } from "../../model/artifact-thread-asks"
import { anchorOfSpan, spanOfAnchor } from "../../model/artifact-anchor"
import { draftBase, draftChanged } from "../../model/artifact-draft"
import {
  artifactHolder,
  artifactKindOf,
  artifactTitleOf,
  clipUtf8,
  type ArtifactBase,
  type ArtifactComment,
  type ArtifactKey,
  type ArtifactRefusal,
  type ArtifactKind,
  type ArtifactVersion,
} from "../../model/artifacts"
import type { ArtifactChoices } from "../../model/chat-details"
import type { FilePart, Message } from "../../model/transcript"
import { agentName, agentOf, type ModelRef } from "../../model/workspace-index"
import {
  CommentsRail,
  findText,
  refusalWords,
  SelectionActions,
  useCommentHighlights,
  type CommentDraft,
  type CommentPost,
} from "./artifact-comments"
import {
  pendingAcknowledged,
  pendingRefused,
  pendingSent,
  pendingStillShown,
  type PendingComment,
} from "../../model/artifact-comment-pending"
import { ArtifactDraft, ArtifactSharing, ShareAction } from "../../../publish/artifact"
import { useCloudSources } from "../../../cloud"
import { ArtifactGlyph } from "./artifact-glyph"
import { ArtifactMerge } from "./artifact-merge-view"
import { appWriterNote } from "../../model/artifact-writer"
import { HtmlPage } from "./html-page"
import { DashboardArtifact } from "./dashboard/dashboard-artifact"
import {
  useArtifact,
  useArtifactDraft,
  useArtifactPorts,
  useArtifactText,
} from "./use-artifact"
import "./artifacts.css"

export interface ArtifactParts {
  readonly title: string
  readonly kind: ArtifactKind
  readonly version: number | undefined
  readonly newest: FilePart | undefined
  readonly gone: boolean
  readonly actions: ReactNode
  readonly body: ReactNode
  readonly leading: ReactNode
  readonly note: ReactNode
  readonly onEscape: (event: KeyboardEvent) => void
}

const RAIL_KEEPS = [
  ".artifact-comments",
  ".artifact-comments-edge",
  ".artifact-selection-actions",
  ".artifact-ask-tool",
  "[data-artifact-action='comments']",
  "[data-radix-popper-content-wrapper]",
].join(", ")

const open = openInBrowser(hasNativeHost())

function spokenAgent(model: ModelRef | undefined): string {
  if (!model) return "the agent"
  return agentName(agentOf(model))
}

const noMessages: readonly Message[] = []
const noComments: readonly ArtifactComment[] = []

export function ArtifactDocument({
  artifact: key,
  chat: sessionId,
  file,
  choices,
  onChoices,
  children,
}: {
  artifact: ArtifactKey
  chat: string | undefined
  file: FilePart | undefined
  choices: ArtifactChoices
  onChoices: (choices: Partial<ArtifactChoices>) => void
  children: (parts: ArtifactParts) => ReactNode
}) {
  const { artifactId } = key
  const { drafts, source, sandbox, newId: requestId } = useArtifactPorts()
  const dispatch = useWorkspaceDispatch()
  const openLink = useCallback(
    (url: string) => {
      if (pagesOpenHere() && /^https?:/i.test(url))
        dispatch(previewLink({ url, sessionId: sessionId ?? null }))
      else open(url)
    },
    [dispatch, sessionId],
  )
  const {
    shown: artifactShown,
    version,
    comments,
    commentsChange,
    relistComments,
    commentsOffered,
    commentsSettled,
    gone,
    editable,
    reread,
  } = useArtifact(key, file)
  const [pendingRows, setPendingRows] = useState<readonly PendingComment[]>([])
  const pendingShown = useMemo(
    () => pendingStillShown(pendingRows, commentsChange),
    [pendingRows, commentsChange],
  )
  useEffect(() => {
    setPendingRows((rows) => {
      const kept = pendingStillShown(rows, commentsChange)
      return kept.length === rows.length ? rows : kept
    })
  }, [commentsChange])
  const [resolveRefusal, setResolveRefusal] = useState<ArtifactRefusal>()
  const listedChange = useRef(commentsChange)
  listedChange.current = commentsChange
  const acknowledge = useCallback(
    (change: number) => {
      if (change > listedChange.current) relistComments()
    },
    [relistComments],
  )
  const { text, heldVersion, failed } = useArtifactText(key, version)
  const { draft, loaded } = useArtifactDraft(key)
  const kind = version
    ? artifactKindOf(version)
    : file
      ? artifactKindOf(file)
      : "document"
  const title = artifactTitleOf(version?.name ?? file?.name ?? "")
  const model = useWorkspaceSelector(
    (state) => (sessionId ? selectSession(state, sessionId) : undefined)?.model,
  )
  const { sessionId: madeIn } = key
  const chatTitle = useWorkspaceSelector(
    (state) => (madeIn ? selectSession(state, madeIn) : undefined)?.title,
  )
  const agent = spokenAgent(model)
  const messages = useWorkspaceSelector(
    (state) => (sessionId ? selectTranscript(state, sessionId) : undefined)?.messages,
  )
  const threadAsks = useMemo(
    () =>
      threadAsksShown(
        messages ?? noMessages,
        artifactId,
        comments ?? noComments,
        commentsSettled,
      ),
    [messages, artifactId, comments, commentsSettled],
  )
  const newest = useMemo<FilePart | undefined>(
    () =>
      artifactShown.version && {
        kind: "file",
        artifactId,
        version: artifactShown.version.version,
        name: artifactShown.version.name,
        digest: artifactShown.version.digest,
        mimeType: artifactShown.version.mimeType,
        size: artifactShown.version.size,
      },
    [artifactShown.version, artifactId],
  )
  const editing =
    kind === "document" && (choices.mode === "editing" || draft !== undefined)
  const [refusal, setRefusal] = useState<ArtifactRefusal | "unknown">()
  const [commentDraft, setCommentDraft] = useState<CommentDraft>()
  const [hovered, setHovered] = useState<string>()
  const [pending, setPending] = useState<string>()
  const editor = useRef<DocumentEditorHandle>(null)
  const shownText = editing ? (draft?.text ?? text) : text
  const shownBase = editing && draft ? draftBase(draft) : heldBase(heldVersion, text)
  const loadedText = useRef<string | undefined>(undefined)

  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const rememberLoaded = useCallback((loaded: string) => {
    loadedText.current = loaded
  }, [])
  const commit = useCallback(
    async function commitOnce(cause: "done" | "close", again = false): Promise<void> {
      if (!drafts) return
      const outcome = await drafts.commit(key, cause)
      if (!mounted.current) return
      if (outcome.kind === "committed") {
        reread()
        setRefusal(undefined)
        if (cause === "done") onChoices({ mode: "viewing" })
      } else if (outcome.kind === "refused") setRefusal(outcome.refusal)
      else if (outcome.kind === "unknown") setRefusal("unknown")
      else if (outcome.kind === "unchanged") {
        setRefusal(undefined)
        if (cause === "done") {
          await drafts.discard(key)
          if (mounted.current) onChoices({ mode: "viewing" })
        }
      } else if (outcome.kind === "merged" && cause === "done" && !again) {
        setRefusal(undefined)
        await commitOnce(cause, true)
      } else setRefusal(undefined)
    },
    [drafts, key, onChoices, reread],
  )
  const committing = useRef(commit)
  committing.current = commit
  useEffect(() => () => void committing.current("close"), [])

  const edit = useCallback(
    (next: string, base: ArtifactBase | undefined) => {
      loadedText.current = next
      if (!drafts || !base || !editing) return
      drafts.edit(key, base, next)
    },
    [drafts, editing, key],
  )

  useEffect(() => {
    if (!editing || !draft || draft.phase === "conflict") return
    if (loadedText.current === undefined || loadedText.current === draft.text) return
    loadedText.current = draft.text
    editor.current?.replaceMarkdown(draft.text)
  }, [editing, draft])

  const post = useCallback(
    async (post: CommentPost): Promise<ArtifactRefusal | undefined> => {
      const shown = heldVersion ?? version
      if (!shown) return "unavailable"
      let commentId: string | undefined
      if (source && (commentsOffered || !post.ask)) {
        const id = requestId()
        const sent: PendingComment = {
          requestId: id,
          text: post.text,
          ...(post.replyTo ? { replyTo: post.replyTo } : {}),
          ...(post.anchor && !post.replyTo ? { quote: post.anchor.quote } : {}),
        }
        setPendingRows((rows) => pendingSent(rows, sent))
        const answer = post.replyTo
          ? await source.reply(key, id, post.replyTo, post.text)
          : await source.comment(key, id, {
              version: shown.version,
              ...(post.anchor ? { anchor: post.anchor } : {}),
              text: post.text,
            })
        if ("refused" in answer) {
          setPendingRows((rows) => pendingRefused(rows, id))
          return answer.refused
        }
        setPendingRows((rows) => pendingAcknowledged(rows, id, answer.change))
        acknowledge(answer.change)
        commentId = post.replyTo ?? answer.commentId
      }
      if (post.ask && sessionId)
        await dispatch(
          sendMessage({
            sessionId,
            initiator: "person",
            text: post.text,
            artifact: {
              artifactId,
              version: shown.version,
              ...(post.quote
                ? { quote: clipUtf8(post.quote, artifactBounds.quoteBytes) }
                : {}),
              ...(commentId ? { commentId } : {}),
            },
          }),
        )
      return undefined
    },
    [
      acknowledge,
      artifactId,
      commentsOffered,
      dispatch,
      heldVersion,
      key,
      requestId,
      sessionId,
      source,
      version,
    ],
  )

  const resolve = useCallback(
    (commentId: string, resolved: boolean) => {
      if (!source) return
      setResolveRefusal(undefined)
      void source.resolve(key, requestId(), commentId, resolved).then((answer) => {
        if (!mounted.current) return
        if ("refused" in answer) setResolveRefusal(answer.refused)
        else acknowledge(answer.change)
      })
    },
    [acknowledge, key, requestId, source],
  )

  const quoteFromSelection = useCallback(
    (wanted: CommentDraft): CommentDraft => {
      const span = editor.current?.getSelectionSource()
      const anchor =
        span && text !== undefined ? anchorOfSpan(text, span, artifactBounds) : undefined
      return anchor ? { ...wanted, anchor, quote: anchor.quote } : wanted
    },
    [text],
  )

  const openedThread = choices.thread
  useEffect(() => {
    if (!openedThread) return
    setCommentDraft({ thread: openedThread })
    onChoices({ thread: undefined })
  }, [openedThread, onChoices])

  const openComments = useCallback(
    (wanted: CommentDraft) => {
      setCommentDraft(wanted.thread ? wanted : quoteFromSelection(wanted))
      onChoices({ comments: true })
    },
    [onChoices, quoteFromSelection],
  )

  const rangesOf = useCallback(
    (comment: ArtifactComment): readonly Range[] => {
      if (!comment.anchor || text === undefined) return []
      const span = spanOfAnchor(text, comment.anchor)
      const range = span ? editor.current?.getSourceDomRange(span) : undefined
      if (range) return [range]
      const content = document.querySelector(".artifact-markdown .nessa-document-content")
      return content ? findText(content, comment.anchor.quote).slice(0, 1) : []
    },
    [text],
  )

  const headings = useMemo(
    () => headingsOf(kind === "document" ? shownText : undefined),
    [kind, shownText],
  )
  const [current, setCurrent] = useState(0)
  const goTo = useRef<(index: number) => void>(undefined)
  const outlineOffered = headings.length >= 2
  const leading = outlineOffered ? (
    <span className="artifact-outline-anchor">
      <Button
        variant="ghost"
        size="icon"
        label={choices.outline ? "Hide outline" : "Show outline"}
        aria-pressed={choices.outline}
        className="artifact-action"
        onClick={() => onChoices({ outline: !choices.outline })}
      >
        <List />
      </Button>
      {choices.outline ? null : (
        <span className="artifact-outline-peek" role="presentation">
          <OutlineList
            headings={headings}
            current={current}
            onGo={(index) => goTo.current?.(index)}
          />
        </span>
      )}
    </span>
  ) : (
    <ArtifactGlyph kind={kind} className="artifact-toolbar-icon" />
  )

  const visibleComments = comments ?? []
  const actions = (
    <>
      {commentsOffered ? (
        <IconAction
          action="comments"
          label="Comments"
          pressed={choices.comments}
          onClick={() => onChoices({ comments: !choices.comments })}
        >
          <MessageSquare />
          {visibleComments.filter((thread) => !thread.resolved).length > 0 ? (
            <span className="artifact-count-dot">
              {visibleComments.filter((thread) => !thread.resolved).length}
            </span>
          ) : null}
        </IconAction>
      ) : null}
      {kind === "document" && !gone && (editable || editing) ? (
        <IconAction
          action="edit"
          label={editing ? "Done editing" : "Edit"}
          pressed={editing}
          onClick={() => (editing ? void commit("done") : onChoices({ mode: "editing" }))}
        >
          <PenLine />
        </IconAction>
      ) : null}
      {file && !gone ? (
        <ShareAction name={title} onLeave={() => dispatch(closeView())} />
      ) : null}
      {file && text !== undefined ? (
        <ShareMenu artifact={key} file={file} kind={kind} text={shownText ?? text} />
      ) : null}
    </>
  )

  const writer = appWriterNote(heldVersion)
  const note = gone ? (
    <span className="artifact-toolbar-note">Deleted</span>
  ) : draft?.unsaved ? (
    <span className="artifact-toolbar-note">Not saved on this device</span>
  ) : refusal ? (
    <span
      className="artifact-toolbar-note"
      role="status"
      data-artifact-refusal={refusal.replaceAll("-", "_")}
    >
      {refusal === "unknown" ? "Not saved yet · Try again" : refusalWords(refusal)}
    </span>
  ) : writer !== undefined ? (
    <span className="artifact-toolbar-note" data-artifact-writer="app">
      {writer}
    </span>
  ) : null

  const unchanged = !draft || !draftChanged(draft)
  const railShown = choices.comments && (commentsOffered || commentDraft?.ask === true)
  const unsent = useRef(false)
  const noteUnsent = useCallback((now: boolean) => {
    unsent.current = now
  }, [])
  const closeRail = useCallback(() => onChoices({ comments: false }), [onChoices])
  const releaseRail = useCallback(() => {
    if (unsent.current) return false
    closeRail()
    return true
  }, [closeRail])
  const dashboardEscape = useRef<() => boolean>(undefined)
  const onEscape = useCallback(
    (event: KeyboardEvent) => {
      if (dashboardEscape.current?.()) {
        event.preventDefault()
        return
      }
      if (!railShown) return
      event.preventDefault()
      releaseRail()
    },
    [railShown, releaseRail],
  )
  const pane = useRef<HTMLDivElement>(null)
  const threadHit = useRef<(x: number, y: number) => boolean>(undefined)
  useEffect(() => {
    const own = pane.current?.ownerDocument
    if (!railShown || !own) return
    const view = pane.current?.closest("[role='dialog']")
    const outside = (event: MouseEvent) => {
      const target = event.target
      if (!(target instanceof Element)) return
      if (target === own.documentElement || target.closest(RAIL_KEEPS)) return
      const dialog = target.closest("[role='dialog'], [role='alertdialog']")
      if (dialog && dialog !== view) return
      if (own.getSelection()?.isCollapsed === false) return
      if (threadHit.current?.(event.clientX, event.clientY)) return
      releaseRail()
    }
    own.addEventListener("click", outside, true)
    return () => own.removeEventListener("click", outside, true)
  }, [railShown, releaseRail])
  const body = (
    <div
      ref={pane}
      className="artifact-pane-body"
      data-artifact-kind={kind}
      data-artifact-mode={editing ? "editing" : "viewing"}
    >
      {gone ? (
        <p className="artifact-pane-note">This was deleted.</p>
      ) : failed ? (
        <p className="artifact-pane-note">This file is not held here any more.</p>
      ) : shownText === undefined || !loaded ? null : draft?.phase === "conflict" &&
        draft.merge ? (
        <ArtifactMerge
          merge={draft.merge}
          agent={agent}
          onSettle={(index, choice) => {
            drafts?.settle(key, index, choice)
            if (drafts?.current(key)?.phase === "editing") void commit("done")
          }}
        />
      ) : kind === "document" ? (
        <MarkdownArtifact
          key={editing ? "edit" : `view:${heldVersion?.digest}`}
          text={shownText}
          base={shownBase}
          editing={editing}
          editor={editor}
          onChange={edit}
          onOpenLink={openLink}
          onLoaded={rememberLoaded}
          onComment={openComments}
          asksOffered={sessionId !== undefined}
          commentsOffered={commentsOffered && unchanged}
          comments={visibleComments}
          rangesOf={rangesOf}
          activeThread={hovered ?? commentDraft?.thread}
          pendingQuote={choices.comments ? pending : undefined}
          onHoverThread={setHovered}
          headings={headings}
          outline={choices.outline && outlineOffered}
          current={current}
          onCurrent={setCurrent}
          goTo={goTo}
          threadHit={threadHit}
        />
      ) : kind === "dashboard" ? (
        <DashboardArtifact
          text={shownText}
          version={heldVersion?.digest ?? ""}
          escapeFirst={dashboardEscape}
          railOpen={railShown}
          mayOpenTrace={railShown ? releaseRail : undefined}
          editedBy={chatTitle}
        />
      ) : kind === "page" ? (
        <HtmlPage
          key={heldVersion?.digest}
          text={shownText}
          title={title}
          sandbox={sandbox}
          onOpenLink={openLink}
        />
      ) : null}
      {railShown ? (
        <CommentsRail
          comments={visibleComments}
          pending={pendingShown}
          resolveRefusal={resolveRefusal}
          agent={agent}
          draft={commentDraft}
          edits={artifactShown.edits}
          asks={threadAsks}
          active={hovered ?? commentDraft?.thread}
          onHover={setHovered}
          onQuote={setPending}
          onClose={closeRail}
          onUnsent={noteUnsent}
          onPost={post}
          onResolve={resolve}
          quotable={kind === "document"}
          offered={!gone}
          asksOffered={sessionId !== undefined}
        />
      ) : null}
    </div>
  )
  return (
    <ArtifactSharing artifact={key}>
      {children({
        title,
        kind,
        version: version?.version,
        newest,
        gone,
        actions,
        body: (
          <div className="artifact-pane">
            {kind === "page" && !gone ? <ArtifactDraft /> : null}
            {body}
          </div>
        ),
        leading,
        note,
        onEscape,
      })}
    </ArtifactSharing>
  )
}

const copyLabels: Readonly<Record<ArtifactKind, string>> = {
  document: "Copy as Markdown",
  page: "Copy HTML",
  dashboard: "Copy JSON",
  file: "Copy text",
}

export function IconAction({
  action,
  label,
  pressed,
  onClick,
  children,
}: {
  action: string
  label: string
  pressed: boolean
  onClick: () => void
  children: ReactNode
}) {
  return (
    <Tooltip side="bottom">
      <Button
        variant="ghost"
        size="icon"
        label={label}
        aria-pressed={pressed}
        className="artifact-action"
        data-artifact-action={action}
        onClick={onClick}
      >
        {children}
      </Button>
    </Tooltip>
  )
}

interface Heading {
  readonly level: number
  readonly text: string
}

function headingsOf(text: string | undefined): readonly Heading[] {
  if (!text) return []
  return [...text.matchAll(/^(#{1,3})\s+(.+)$/gm)].map(
    ([, marks = "", heading = ""]) => ({
      level: marks.length,
      text: heading.trim(),
    }),
  )
}

function heldBase(
  version: ArtifactVersion | undefined,
  text: string | undefined,
): ArtifactBase | undefined {
  return version && text !== undefined
    ? { version: version.version, mimeType: version.mimeType, text }
    : undefined
}

function MarkdownArtifact({
  text,
  base,
  editing,
  editor,
  onChange,
  onOpenLink,
  onLoaded,
  onComment,
  asksOffered,
  commentsOffered,
  comments,
  rangesOf,
  activeThread,
  pendingQuote,
  onHoverThread,
  headings,
  outline,
  current,
  onCurrent,
  goTo,
  threadHit,
}: {
  text: string
  base: ArtifactBase | undefined
  editing: boolean
  editor: RefObject<DocumentEditorHandle | null>
  onOpenLink: (url: string) => void
  onChange: (text: string, base: ArtifactBase | undefined) => void
  onLoaded: (text: string) => void
  onComment: (draft: CommentDraft) => void
  asksOffered: boolean
  commentsOffered: boolean
  comments: readonly ArtifactComment[]
  rangesOf: (comment: ArtifactComment) => readonly Range[]
  activeThread: string | undefined
  pendingQuote: string | undefined
  onHoverThread: (thread?: string) => void
  headings: readonly Heading[]
  outline: boolean
  current: number
  onCurrent: (index: number) => void
  goTo: RefObject<((index: number) => void) | undefined>
  threadHit: RefObject<((x: number, y: number) => boolean) | undefined>
}) {
  const [initial] = useState(text)
  const [loadedBase] = useState(base)
  useEffect(() => {
    onLoaded(initial)
  }, [initial, onLoaded])
  const scroller = useRef<HTMLDivElement>(null)
  const openThread = useCallback((thread: string) => onComment({ thread }), [onComment])
  useScrolledEdge(scroller)
  useCommentHighlights(
    scroller,
    threadHit,
    comments,
    rangesOf,
    { active: activeThread, pending: pendingQuote },
    { open: openThread, hover: onHoverThread },
  )
  const nodes = useCallback(() => {
    const found = [...(scroller.current?.querySelectorAll("h1, h2, h3") ?? [])]
    return headings.map((heading) =>
      found.find((node) => node.textContent?.trim() === heading.text),
    )
  }, [headings])
  useEffect(() => {
    let chosen: number | undefined
    const root = scroller.current
    goTo.current = (index) => {
      chosen = index
      onCurrent(index)
      nodes()[index]?.scrollIntoView({ block: "start", behavior: "smooth" })
    }
    if (!root) return
    const track = () => {
      if (chosen !== undefined) return
      const box = root.getBoundingClientRect()
      const top = box.top + box.height / 4
      let index = 0
      nodes().forEach((node, at) => {
        if (node && node.getBoundingClientRect().top <= top) index = at
      })
      onCurrent(index)
    }
    const settle = () => {
      chosen = undefined
    }
    const release = () => {
      if (chosen === undefined) return
      chosen = undefined
      track()
    }
    track()
    root.addEventListener("scroll", track, { passive: true })
    root.addEventListener("scrollend", settle)
    root.addEventListener("wheel", release, { passive: true })
    root.addEventListener("touchmove", release, { passive: true })
    root.addEventListener("keydown", release)
    return () => {
      root.removeEventListener("scroll", track)
      root.removeEventListener("scrollend", settle)
      root.removeEventListener("wheel", release)
      root.removeEventListener("touchmove", release)
      root.removeEventListener("keydown", release)
    }
  }, [nodes, onCurrent, goTo])
  return (
    <div className="artifact-markdown-frame" data-outline={outline || undefined}>
      <nav className="artifact-outline-panel" aria-label="Outline" inert={!outline}>
        {headings.length >= 2 ? (
          <OutlineList
            headings={headings}
            current={current}
            onGo={(index) => goTo.current?.(index)}
          />
        ) : null}
      </nav>
      <div className="artifact-markdown" ref={scroller}>
        <DocumentEditor
          ref={editor}
          className="artifact-document"
          defaultMarkdown={initial}
          readOnly={!editing}
          onMarkdownChange={(next) => onChange(next, loadedBase)}
          onOpenLink={(href) => {
            try {
              const url = new URL(href)
              if (["https:", "http:", "mailto:"].includes(url.protocol))
                onOpenLink(url.href)
            } catch {
              return
            }
          }}
          label="Artifact text"
          toolbarEnd={
            asksOffered ? (
              <DocumentToolButton
                wide
                label="Ask agent"
                className="artifact-ask-tool"
                onClick={() => onComment({ ask: true })}
              >
                <Sparkle />
                Ask agent
              </DocumentToolButton>
            ) : undefined
          }
        />
        {commentsOffered ? (
          <SelectionActions
            surface={scroller}
            onComment={onComment}
            asksOffered={asksOffered}
          />
        ) : null}
      </div>
    </div>
  )
}

function OutlineList({
  headings,
  current,
  onGo,
}: {
  headings: readonly Heading[]
  current: number
  onGo: (index: number) => void
}) {
  return (
    <div className="artifact-outline-list">
      {headings.map((heading, index) => (
        <button
          key={index}
          type="button"
          data-level={heading.level}
          data-current={index === current || undefined}
          onClick={() => onGo(index)}
        >
          {heading.text}
        </button>
      ))}
    </div>
  )
}

function ShareMenu({
  artifact,
  file,
  kind,
  text,
}: {
  artifact: ArtifactKey
  file: FilePart
  kind: ArtifactKind
  text: string
}) {
  const { save } = useSaveHeldFile(artifactHolder(artifact), file, file.name)
  const { publish } = useCloudSources()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Tooltip side="bottom">
          <Button
            variant="ghost"
            size="icon"
            label={publish ? "Copy or save" : "Share"}
            className="artifact-action"
            data-artifact-action="share"
          >
            {publish ? <Download /> : <Share />}
          </Button>
        </Tooltip>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={6} className="artifact-menu">
        <DropdownMenuItem onSelect={() => void writeClipboardText(text)}>
          <Copy />
          {copyLabels[kind]}
        </DropdownMenuItem>
        {save ? (
          <DropdownMenuItem onSelect={save}>
            <Download />
            Save as file…
          </DropdownMenuItem>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function useScrolledEdge(surface: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const root = surface.current
    const main = root?.closest("[data-slot=focus-view-main]")
    if (!root || !main) return
    const mark = () => main.toggleAttribute("data-scrolled", root.scrollTop > 2)
    mark()
    root.addEventListener("scroll", mark, { passive: true })
    return () => {
      root.removeEventListener("scroll", mark)
      main.removeAttribute("data-scrolled")
    }
  }, [surface])
}
