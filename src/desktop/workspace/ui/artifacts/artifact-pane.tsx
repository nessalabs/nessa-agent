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
  return <>{children({ title, kind, version, actions, body })}</>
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
      {({ title, kind, version, actions, body }) => (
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
                <ArtifactGlyph kind={kind} className="artifact-toolbar-icon" />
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

function MarkdownArtifact({
  text,
  mode,
  onComment,
  onChange,
  comments,
  activeThread,
  pendingQuote,
  onHoverThread,
}: {
  text: string
  mode: ArtifactMode
  onComment: (draft: CommentDraft) => void
  onChange: (text: string) => void
  comments: readonly ArtifactComment[]
  activeThread: string | undefined
  pendingQuote: string | undefined
  onHoverThread: (thread?: string) => void
}) {
  const [initial] = useState(text)
  const headings = useMemo(
    () =>
      [...text.matchAll(/^(#{1,3})\s+(.+)$/gm)].map(([, marks = "", heading = ""]) => ({
        level: marks.length,
        text: heading.trim(),
      })),
    [text],
  )
  const scroller = useRef<HTMLDivElement>(null)
  const openThread = useCallback((thread: string) => onComment({ thread }), [onComment])
  useCommentHighlights(
    scroller,
    comments,
    { active: activeThread, pending: pendingQuote },
    { open: openThread, hover: onHoverThread },
  )
  return (
    <div className="artifact-markdown-frame">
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
      {headings.length >= 2 ? (
        <OutlineRail headings={headings} scroller={scroller} />
      ) : null}
    </div>
  )
}

function OutlineRail({
  headings,
  scroller,
}: {
  headings: readonly { level: number; text: string }[]
  scroller: RefObject<HTMLDivElement | null>
}) {
  const [current, setCurrent] = useState(0)
  const nodes = useCallback(() => {
    const found = [...(scroller.current?.querySelectorAll("h1, h2, h3") ?? [])]
    return headings.map((heading) =>
      found.find((node) => node.textContent?.trim() === heading.text),
    )
  }, [headings, scroller])
  useEffect(() => {
    const root = scroller.current
    if (!root) return
    const track = () => {
      const top = root.getBoundingClientRect().top + 96
      let index = 0
      nodes().forEach((node, at) => {
        if (node && node.getBoundingClientRect().top <= top) index = at
      })
      setCurrent(index)
    }
    track()
    root.addEventListener("scroll", track, { passive: true })
    return () => root.removeEventListener("scroll", track)
  }, [nodes, scroller])
  const go = (index: number) =>
    nodes()[index]?.scrollIntoView({ block: "start", behavior: "smooth" })
  return (
    <nav className="artifact-outline-rail" aria-label="Outline">
      <div className="artifact-outline-ticks" aria-hidden="true">
        {headings.map((heading, index) => (
          <span
            key={index}
            data-level={heading.level}
            data-current={index === current || undefined}
          />
        ))}
      </div>
      <div className="artifact-outline-list">
        {headings.map((heading, index) => (
          <button
            key={index}
            type="button"
            data-level={heading.level}
            data-current={index === current || undefined}
            onClick={() => go(index)}
          >
            {heading.text}
          </button>
        ))}
      </div>
    </nav>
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
