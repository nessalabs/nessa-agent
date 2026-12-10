import { useEffect, useMemo, useRef, useState, type PointerEvent } from "react"
import {
  AppWindow,
  Check,
  ChevronDown,
  Copy,
  Download,
  Eye,
  FileText,
  FolderOpen,
  History,
  List,
  MessageSquare,
  MoreHorizontal,
  PanelRightClose,
  PanelRightOpen,
  PenLine,
  Share,
  Sparkle,
  Trash2,
  Users,
  X,
} from "lucide-react"
import { DocumentEditor } from "@nessa-ui/react/lazy/document-editor"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@nessa-ui/react/dropdown-menu"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import { agentName, agentOf } from "../../model/workspace-index"
import {
  CommentsRail,
  SelectionActions,
  useArtifactComments,
  type CommentDraft,
} from "./artifact-comments"
import { openView } from "../../adapters/store/commands"
import { saveArtifactEdit, useArtifactBody } from "./artifact-body"
import {
  artifactKind,
  artifacts,
  artifactTitle,
  type ArtifactMode,
  type OpenArtifact,
} from "./open-artifact"
import "./artifacts.css"

export function ArtifactPane({ open }: { open: OpenArtifact }) {
  const { sessionId, file, mode } = open
  const kind = artifactKind(file) ?? "markdown"
  const { text, version, failed } = useArtifactBody(sessionId, file)
  const title = artifactTitle(file, text)
  const [outline, setOutline] = useState(false)
  const [comments, setComments] = useState<CommentDraft | "open">()
  const threads = useArtifactComments(file.name)
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  const agent = model ? spokenAgent(agentName(agentOf(model))) : "the agent"
  const comment = (draft: CommentDraft) => setComments(draft)
  const Icon = kind === "html" ? AppWindow : FileText
  return (
    <section
      className="artifact-pane"
      aria-label={title}
      data-artifact-pane={file.name}
      data-artifact-mode={mode}
    >
      <header className="artifact-pane-header">
        <Icon aria-hidden="true" className="artifact-pane-icon" />
        <span className="artifact-pane-title">{title}</span>
        <TitleMenu sessionId={sessionId} version={version} />
        <span className="artifact-pane-spacer" />
        <button
          type="button"
          className="artifact-icon-button"
          aria-label={open.chatHidden ? "Show chat" : "Hide chat"}
          title={open.chatHidden ? "Show chat" : "Hide chat"}
          onClick={() => artifacts.toggleChat()}
        >
          {open.chatHidden ? <PanelRightOpen /> : <PanelRightClose />}
        </button>
        <button
          type="button"
          className="artifact-icon-button"
          aria-label="Close"
          title="Close"
          onClick={() => artifacts.close()}
        >
          <X />
        </button>
      </header>
      <div className="artifact-pane-toolbar">
        {kind === "markdown" ? (
          <button
            type="button"
            className="artifact-icon-button"
            aria-label="Outline"
            title="Outline"
            aria-pressed={outline}
            onClick={() => setOutline(!outline)}
          >
            <List />
          </button>
        ) : null}
        <span className="artifact-pane-spacer" />
        <button
          type="button"
          className="artifact-text-button"
          aria-label="Comments"
          aria-pressed={comments !== undefined}
          onClick={() => setComments(comments ? undefined : "open")}
        >
          <MessageSquare />
          {threads.length > 0 ? (
            <span className="artifact-count">{threads.length}</span>
          ) : null}
        </button>
        <ModeMenu mode={mode} kind={kind} />
        <ShareMenu kind={kind} />
      </div>
      <div className="artifact-pane-body" data-artifact-kind={kind}>
        {failed ? (
          <p className="artifact-pane-note">This file is not held here any more.</p>
        ) : text === undefined ? null : kind === "markdown" ? (
          <MarkdownArtifact
            key={`${sessionId}\n${file.name}`}
            text={text}
            mode={mode}
            outline={outline}
            agent={agent}
            onComment={comment}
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
            onClose={() => setComments(undefined)}
          />
        ) : null}
      </div>
    </section>
  )
}

function MarkdownArtifact({
  text,
  mode,
  outline,
  agent,
  onComment,
  onChange,
}: {
  text: string
  mode: ArtifactMode
  outline: boolean
  agent: string
  onComment: (draft: CommentDraft) => void
  onChange: (text: string) => void
}) {
  const [initial] = useState(text)
  const headings = useMemo(
    () =>
      [...text.matchAll(/^(#{2,3})\s+(.+)$/gm)].map(([, marks = "", heading = ""]) => ({
        level: marks.length,
        text: heading,
      })),
    [text],
  )
  const scroller = useRef<HTMLDivElement>(null)
  return (
    <div
      className="artifact-markdown"
      ref={scroller}
      {...(outline ? { "data-outline": "" } : {})}
    >
      {outline ? (
        <nav className="artifact-outline" aria-label="Outline">
          {headings.map((heading, index) => (
            <button
              key={index}
              type="button"
              data-level={heading.level}
              onClick={() => {
                const found = [
                  ...(scroller.current?.querySelectorAll("h2, h3") ?? []),
                ].find((node) => node.textContent?.trim() === heading.text.trim())
                found?.scrollIntoView({ block: "start", behavior: "smooth" })
              }}
            >
              {heading.text}
            </button>
          ))}
        </nav>
      ) : null}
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
            Ask {agent}
          </button>
        }
      />
      <SelectionActions surface={scroller} agent={agent} onComment={onComment} />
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

function ModeMenu({ mode, kind }: { mode: ArtifactMode; kind: "markdown" | "html" }) {
  const choices: readonly [ArtifactMode, string, string, typeof Eye][] = [
    [
      "viewing",
      "Viewing",
      kind === "html" ? "See the page as it runs" : "Read without changing it",
      Eye,
    ],
    [
      "editing",
      "Editing",
      kind === "html" ? "Change the source beside the page" : "Change the text directly",
      PenLine,
    ],
  ]
  const [, label, , Icon] = choices.find(([value]) => value === mode) ?? choices[0]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="artifact-text-button" data-artifact-mode-menu="">
          <Icon />
          {label}
          <ChevronDown className="artifact-chevron" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="artifact-menu">
        {choices.map(([value, name, detail, ItemIcon]) => (
          <DropdownMenuItem key={value} onSelect={() => artifacts.mode(value)}>
            <ItemIcon />
            <span className="artifact-menu-text">
              <span>{name}</span>
              <span className="artifact-menu-detail">{detail}</span>
            </span>
            {value === mode ? <Check className="artifact-menu-check" /> : null}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function ShareMenu({ kind }: { kind: "markdown" | "html" }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="artifact-text-button" data-artifact-share="">
          <Share />
          Share
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="artifact-menu">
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

function TitleMenu({ sessionId, version }: { sessionId: string; version: number }) {
  const dispatch = useWorkspaceDispatch()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="artifact-icon-button"
          aria-label="More"
          data-artifact-title-menu=""
        >
          <MoreHorizontal />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="artifact-menu">
        <DropdownMenuItem>
          <PenLine />
          Rename…
        </DropdownMenuItem>
        <DropdownMenuItem
          onSelect={() => {
            artifacts.close()
            void dispatch(openView({ kind: "outputs", sessionId }))
          }}
        >
          <FolderOpen />
          Show in Outputs
        </DropdownMenuItem>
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
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function ArtifactResizeEdge({ open }: { open: OpenArtifact }) {
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    const pane = event.currentTarget.parentElement
    if (!pane) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const box = pane.getBoundingClientRect()
    const move = (moved: globalThis.PointerEvent) =>
      artifacts.resize((moved.clientX - box.left) / box.width)
    const up = () => {
      window.removeEventListener("pointermove", move)
      window.removeEventListener("pointerup", up)
    }
    window.addEventListener("pointermove", move)
    window.addEventListener("pointerup", up)
  }
  if (open.chatHidden) return null
  return (
    <div
      className="artifact-resize-edge"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize document"
      onPointerDown={onPointerDown}
    />
  )
}

const providerNames: Record<string, string> = {
  anthropic: "Claude",
  openai: "Codex",
  opencode: "OpenCode",
}

function spokenAgent(name: string): string {
  return providerNames[name] ?? name
}
