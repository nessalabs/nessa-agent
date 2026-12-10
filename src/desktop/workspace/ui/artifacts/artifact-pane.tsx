import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import type { FilePart } from "../../model/transcript"
import {
  Code,
  Copy,
  List,
  Download,
  FolderOpen,
  History,
  MessageSquare,
  PenLine,
  Share,
  Sparkle,
  Trash2,
  Users,
} from "lucide-react"
import { DocumentEditor } from "@nessa-ui/react/lazy/document-editor"
import { FocusView } from "@nessa-ui/react/focus-view"
import { Button } from "@nessa-ui/react/button"
import { Tooltip } from "@nessa-ui/react/tooltip"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@nessa-ui/react/dropdown-menu"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import { agentName, agentOf, modelName, type ModelRef } from "../../model/workspace-index"
import {
  CommentsRail,
  SelectionActions,
  useArtifactComments,
  useCommentHighlights,
  type ArtifactComment,
  type CommentDraft,
} from "./artifact-comments"
import { openView } from "../../adapters/store/commands"
import { Conversation } from "../panes/conversation"
import { saveArtifactEdit, useArtifactBody } from "./artifact-body"
import { ArtifactGlyph } from "./artifact-glyph"
import { useArtifactLinks } from "./artifact-links"
import {
  artifactKind,
  artifacts,
  artifactTitle,
  type ArtifactMode,
  type ArtifactWidth,
  type OpenArtifact,
} from "./open-artifact"
import "../chat-views/chat-views.css"
import "./artifacts.css"

const ignoreHeading = () => {}

export interface ArtifactParts {
  readonly title: string
  readonly kind: "markdown" | "html"
  readonly version: number
  readonly actions: ReactNode
  readonly body: ReactNode
  readonly leading: ReactNode
  readonly outlineButton: ReactNode
}

export function ArtifactDocument({
  sessionId,
  file,
  mode,
  onModeChange,
  children,
}: {
  sessionId: string
  file: FilePart
  mode: ArtifactMode
  onModeChange: (mode: ArtifactMode) => void
  children: (parts: ArtifactParts) => ReactNode
}) {
  const kind = artifactKind(file) ?? "markdown"
  const { text, version, failed } = useArtifactBody(sessionId, file)
  const title = artifactTitle(file, text)
  const [comments, setComments] = useState<CommentDraft | "open">()
  const threads = useArtifactComments(file.name)
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  const agent = model ? spokenAgent(model) : "the agent"
  const comment = useCallback((draft: CommentDraft) => setComments(draft), [])
  const [hovered, setHovered] = useState<string>()
  const [pending, setPending] = useState<string>()
  const hover = useCallback((thread?: string) => setHovered(thread), [])
  const pend = useCallback((quote?: string) => setPending(quote), [])
  const activeThread =
    hovered ?? (comments && comments !== "open" ? comments.thread : undefined)
  const editing = mode === "editing"
  const headings = useMemo(
    () => headingsOf(kind === "markdown" ? text : undefined),
    [kind, text],
  )
  const [outline, setOutline] = useState(false)
  const [current, setCurrent] = useState(0)
  const goTo = useRef<(index: number) => void>(undefined)
  const outlineButton =
    headings.length >= 2 ? (
      <span className="artifact-outline-anchor">
        <Button
          variant="ghost"
          size="icon"
          label={outline ? "Hide outline" : "Show outline"}
          aria-pressed={outline}
          className="artifact-action"
          onClick={() => setOutline(!outline)}
        >
          <List />
        </Button>
        {outline ? null : (
          <span className="artifact-outline-peek" role="presentation">
            <OutlineList
              headings={headings}
              current={current}
              onGo={(index) => goTo.current?.(index)}
            />
          </span>
        )}
      </span>
    ) : null
  const leading = outlineButton ?? (
    <ArtifactGlyph kind={kind} className="artifact-toolbar-icon" />
  )
  const actions = (
    <>
      <IconAction
        label="Comments"
        pressed={comments !== undefined}
        onClick={() => setComments(comments ? undefined : "open")}
      >
        <MessageSquare />
        {threads.length > 0 ? (
          <span className="artifact-count-dot">{threads.length}</span>
        ) : null}
      </IconAction>
      <IconAction
        label={editing ? "Done editing" : "Edit"}
        pressed={editing}
        onClick={() => onModeChange(editing ? "viewing" : "editing")}
      >
        <PenLine />
      </IconAction>
      <ShareMenu kind={kind} />
    </>
  )
  const body = (
    <div
      className="artifact-pane-body"
      data-artifact-kind={kind}
      data-artifact-mode={mode}
    >
      {failed ? (
        <p className="artifact-pane-note">This file is not held here any more.</p>
      ) : text === undefined ? null : kind === "markdown" ? (
        <MarkdownArtifact
          key={`${sessionId}\n${file.name}`}
          text={text}
          mode={mode}
          onComment={comment}
          comments={threads}
          activeThread={activeThread}
          pendingQuote={comments ? pending : undefined}
          onHoverThread={hover}
          onChange={(next) => saveArtifactEdit(sessionId, file, next)}
          headings={headings}
          outline={outline && headings.length >= 2}
          current={current}
          onCurrent={setCurrent}
          goTo={goTo}
        />
      ) : (
        <HtmlArtifact
          key={`${sessionId}\n${file.name}`}
          text={text}
          mode={mode}
          onChange={(next) => saveArtifactEdit(sessionId, file, next)}
        />
      )}
      {comments ? (
        <CommentsRail
          name={file.name}
          agent={agent}
          draft={comments === "open" ? undefined : comments}
          active={activeThread}
          onHover={hover}
          onQuote={pend}
          onClose={() => setComments(undefined)}
        />
      ) : null}
    </div>
  )
  return <>{children({ title, kind, version, actions, body, leading, outlineButton })}</>
}

export function ArtifactView({ open }: { open: OpenArtifact }) {
  const { sessionId, file, mode } = open
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  return (
    <ArtifactDocument
      sessionId={sessionId}
      file={file}
      mode={mode}
      onModeChange={artifacts.mode}
    >
      {({ title, kind, version, actions, body, leading }) => (
        <FocusView
          open
          onOpenChange={(next) => {
            if (!next) artifacts.close()
          }}
          title={title}
          className="artifact-view"
          data-artifact-pane={file.name}
          data-artifact-mode={mode}
          data-artifact-width={open.width}
          menu={
            <TitleMenuItems
              sessionId={sessionId}
              version={version}
              kind={kind}
              mode={mode}
              onModeChange={artifacts.mode}
              width={kind === "markdown" ? open.width : undefined}
            />
          }
          sideChat={{
            label: session?.title ?? "Chat",
            shown: !open.chatHidden,
            onShownChange: (shown) => {
              if (shown === open.chatHidden) artifacts.toggleChat()
            },
            content: open.chatHidden ? null : (
              <div className="chat-views-side-chat" data-chat-views-side={sessionId}>
                <Conversation sessionId={sessionId} onHeadingVisible={ignoreHeading} />
              </div>
            ),
          }}
          toolbar={
            <div className="artifact-toolbar">
              <span className="artifact-toolbar-name">
                {leading}
                <span className="artifact-toolbar-title" aria-hidden="true">
                  {title}
                </span>
              </span>
              <span className="artifact-toolbar-spacer" />
              {actions}
              <span className="artifact-toolbar-divider" aria-hidden="true" />
            </div>
          }
        >
          {body}
        </FocusView>
      )}
    </ArtifactDocument>
  )
}

export function IconAction({
  label,
  pressed,
  onClick,
  children,
}: {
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

function MarkdownArtifact({
  text,
  mode,
  onComment,
  onChange,
  comments,
  activeThread,
  pendingQuote,
  onHoverThread,
  headings,
  outline,
  current,
  onCurrent,
  goTo,
}: {
  text: string
  mode: ArtifactMode
  onComment: (draft: CommentDraft) => void
  onChange: (text: string) => void
  comments: readonly ArtifactComment[]
  activeThread: string | undefined
  pendingQuote: string | undefined
  onHoverThread: (thread?: string) => void
  headings: readonly Heading[]
  outline: boolean
  current: number
  onCurrent: (index: number) => void
  goTo: RefObject<((index: number) => void) | undefined>
}) {
  const [initial] = useState(text)
  const scroller = useRef<HTMLDivElement>(null)
  const openThread = useCallback((thread: string) => onComment({ thread }), [onComment])
  useArtifactLinks(scroller, mode === "editing")
  useCommentHighlights(
    scroller,
    comments,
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
          className="artifact-document"
          defaultMarkdown={initial}
          readOnly={mode === "viewing"}
          onMarkdownChange={onChange}
          label="Artifact text"
          toolbarEnd={
            <button
              type="button"
              className="artifact-ask-tool"
              onClick={() => onComment({ ask: true })}
            >
              <Sparkle />
              Ask agent
            </button>
          }
        />
        <SelectionActions surface={scroller} onComment={onComment} />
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

function HtmlArtifact({
  text,
  mode,
  onChange,
}: {
  text: string
  mode: ArtifactMode
  onChange: (text: string) => void
}) {
  const [draft, setDraft] = useState(text)
  const [shown, setShown] = useState(text)
  useEffect(() => {
    if (mode === "editing") return
    if (draft !== shown) {
      setShown(draft)
      onChange(draft)
    }
  }, [mode, draft, shown, onChange])
  if (mode === "editing")
    return (
      <div className="artifact-html-split">
        <textarea
          className="artifact-source"
          spellCheck={false}
          aria-label="HTML source"
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={() => {
            setShown(draft)
            onChange(draft)
          }}
        />
        <iframe
          className="artifact-frame"
          title="Preview"
          sandbox="allow-scripts"
          srcDoc={shown}
        />
      </div>
    )
  return (
    <iframe
      className="artifact-frame"
      title="Page"
      sandbox="allow-scripts"
      srcDoc={shown}
    />
  )
}

function ShareMenu({ kind }: { kind: "markdown" | "html" }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Tooltip side="bottom">
          <Button
            variant="ghost"
            size="icon"
            label="Share"
            className="artifact-action"
            data-artifact-share=""
          >
            <Share />
          </Button>
        </Tooltip>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={6} className="artifact-menu">
        <DropdownMenuItem>
          <Users />
          Share with people…
        </DropdownMenuItem>
        <DropdownMenuItem>
          <Copy />
          {kind === "html" ? "Copy HTML" : "Copy as Markdown"}
        </DropdownMenuItem>
        <DropdownMenuItem>
          <Download />
          Save as file…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function TitleMenuItems({
  sessionId,
  version,
  kind,
  mode,
  onModeChange,
  width,
  inOutputs,
}: {
  sessionId: string
  version: number
  kind: "markdown" | "html"
  mode: ArtifactMode
  onModeChange: (mode: ArtifactMode) => void
  width: ArtifactWidth | undefined
  inOutputs?: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  return (
    <>
      {width ? (
        <>
          <DropdownMenuLabel className="artifact-menu-label">
            Page width
          </DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={width}
            onValueChange={(value) =>
              artifacts.width(value === "wide" ? "wide" : "standard")
            }
          >
            <DropdownMenuRadioItem
              value="standard"
              onSelect={(event) => event.preventDefault()}
            >
              Standard
            </DropdownMenuRadioItem>
            <DropdownMenuRadioItem
              value="wide"
              onSelect={(event) => event.preventDefault()}
            >
              Wide
            </DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
        </>
      ) : null}
      {kind === "html" ? (
        <DropdownMenuItem
          onSelect={() => onModeChange(mode === "editing" ? "viewing" : "editing")}
        >
          <Code />
          {mode === "editing" ? "Hide source" : "View source"}
        </DropdownMenuItem>
      ) : null}
      <DropdownMenuItem>
        <PenLine />
        Rename…
      </DropdownMenuItem>
      {inOutputs ? null : (
        <DropdownMenuItem
          onSelect={() => {
            artifacts.close()
            void dispatch(openView({ kind: "outputs", sessionId }))
          }}
        >
          <FolderOpen />
          Show in Outputs
        </DropdownMenuItem>
      )}
      <DropdownMenuItem>
        <History />
        Versions
        <span className="artifact-menu-trailing">{version}</span>
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <DropdownMenuItem variant="destructive">
        <Trash2 />
        Delete…
      </DropdownMenuItem>
    </>
  )
}

function spokenAgent(model: ModelRef): string {
  const agent = agentOf(model)
  const name = agentName(agent)
  return name === agent ? (modelName(model).split(" ")[0] ?? name) : name
}
