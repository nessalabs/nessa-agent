import { artifactBounds } from "@nessa/client/internal"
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
import "@nessa-ui/react/document-editor.css"
import { DocumentEditor } from "@nessa-ui/react/lazy/document-editor"
import { LiveDocumentEditor } from "@nessa-ui/react/lazy/live-document-editor"
import { DocumentPeople } from "@nessa-ui/react/document-people"
import type { DocumentEditorHandle } from "@nessa-ui/react/document-editor"
import type {
  LiveDocumentEditorHandle,
  LivePerson,
} from "@nessa-ui/react/live-document-editor"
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
import { useSaveShown, type SavingFile } from "./use-save-shown"
import { agentDocumentImage, useReadHeldFile } from "../../../../conversation"
import { previewLink } from "../../adapters/store/link-commands"
import { pagesOpenHere } from "../link-preview/use-link-clicks"
import { openInBrowser } from "../../../settings/adapters/boat-gateway"
import { closeView, sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { threadAsksShown } from "../../model/artifact-thread-asks"
import { spanOfAnchor } from "../../model/artifact-anchor"
import { anchorNow, commentPlace, onlySpanOf } from "../../model/comment-place"
import { firstLineOf, titled } from "../../model/first-line"
import { draftBase } from "../../model/artifact-draft"
import {
  artifactHolder,
  artifactKindOf,
  artifactTextOf,
  artifactTitleOf,
  clipUtf8,
  fileOfVersion,
  type ArtifactAnchor,
  type ArtifactBase,
  type ArtifactComment,
  type ArtifactKey,
  type ArtifactRefusal,
  type ArtifactKind,
  type ArtifactVersion,
} from "../../model/artifacts"
import { parseQualifiedId } from "../../model/gateway-id"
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
import {
  notSavedNote,
  isLive,
  offersEditing,
  overNote,
  useKeepName,
  useKeptName,
  useLiveDoc,
  type NamedDoc,
  type DocSession,
  type Lost,
  type SavedVersion,
} from "../../../live-docs"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import { ArtifactGlyph } from "./artifact-glyph"
import { ArtifactMerge } from "./artifact-merge-view"
import { appWriterNote } from "../../model/artifact-writer"
import { HtmlPage } from "./html-page"
import { DashboardArtifact } from "./dashboard/dashboard-artifact"
import { InvestigationArtifact } from "./investigation/investigation-artifact"
import { isStillLooking } from "../../model/investigation/wording"
import { outlineWriter } from "../../model/outline-writer"
import { useAskInChat } from "./investigation/use-ask-in-chat"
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

type Editor = Omit<DocumentEditorHandle, "replaceMarkdown"> &
  Partial<Pick<DocumentEditorHandle, "replaceMarkdown">> &
  Partial<Pick<LiveDocumentEditorHandle, "showPerson">>

const nobody: readonly LivePerson[] = []
const noMessages: readonly Message[] = []
const noComments: readonly ArtifactComment[] = []

function namedDoc(
  version: ArtifactVersion | undefined,
  madeIn: string | undefined,
): NamedDoc | undefined {
  if (version === undefined) return undefined
  const { name, title, mediaType: mimeType, size, digest, recordedAt, author } = version
  return {
    name,
    ...(title === undefined ? {} : { title }),
    mediaType: mimeType,
    size,
    version: version.version,
    digest,
    recordedAtMs: recordedAt,
    publisher: author.kind === "agent" ? "agent" : "person",
    ...(madeIn === undefined ? {} : { conversationId: parseQualifiedId(madeIn).rawId }),
  }
}

function isTitledByText(named: boolean | undefined, file: FilePart | undefined) {
  return named === undefined ? file?.title !== undefined : !named
}

function commentNotSent(title: string, refusal: ArtifactRefusal, text: string) {
  return {
    key: `comment:${text}`,
    title: title ? `Your comment on ${title} wasn’t sent` : "Your comment wasn’t sent",
    body: `${refusalWords(refusal)} You wrote: ${text}`,
    details: text,
    copyLabel: "Copy what you wrote",
  }
}

type SavedForComment =
  | { readonly version: number; readonly anchor: ArtifactAnchor }
  | { readonly refused: ArtifactRefusal }

const notSavedRefusals: Readonly<
  Record<Extract<SavedVersion, { refused: string }>["refused"], ArtifactRefusal>
> = {
  read_only: "not-saved-yet",
  full: "version-cap",
  away: "stale-version",
}

export function ArtifactDocument({
  artifact: key,
  chat: sessionId,
  file: given,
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
  const { artifactId, gatewayId } = key
  const { drafts, liveDocs, source, sandbox, newId: requestId } = useArtifactPorts()
  const dispatch = useWorkspaceDispatch()
  const keptName = useKeptName(liveDocs, key, given === undefined)
  const file = useMemo<FilePart | undefined>(
    () => given ?? (keptName && { ...keptName, kind: "file", artifactId }),
    [given, keptName, artifactId],
  )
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
  const { draft: waiting, loaded } = useArtifactDraft(key)
  const kind = version
    ? artifactKindOf(version)
    : file
      ? artifactKindOf(file)
      : "document"
  const model = useWorkspaceSelector(
    (state) => (sessionId ? selectSession(state, sessionId) : undefined)?.model,
  )
  const isListed = useWorkspaceSelector(
    (state) => sessionId !== undefined && selectSession(state, sessionId) !== undefined,
  )
  const askInChat = useAskInChat(sessionId)
  const { sessionId: madeIn } = key
  const isRunning = useWorkspaceSelector((state) =>
    isStillLooking(
      madeIn ? selectSession(state, madeIn) : undefined,
      heldVersion?.recordedAt,
    ),
  )
  const writtenBy = useWorkspaceSelector((state) =>
    outlineWriter(madeIn ? selectSession(state, madeIn) : undefined, version),
  )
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
  const raise = useRaiseFailure()
  const titleNow = useRef("")
  const tellNotSaved = useCallback(
    (lost: Lost) =>
      new Promise<void>((seen) =>
        raise({ ...notSavedNote(titleNow.current, lost), seen }),
      ),
    [raise],
  )
  const liveDoc = useLiveDoc(
    liveDocs,
    { gatewayId, artifactId },
    { waits: waiting !== undefined, editing: choices.mode === "editing" },
    tellNotSaved,
  )
  const openedAt = useRef(heldVersion?.digest)
  if (liveDoc?.shown.at === "opening") openedAt.current = heldVersion?.digest
  const live =
    kind === "document" && !gone && loaded && liveDoc && isLive(liveDoc.shown)
      ? liveDoc
      : undefined
  const draft = live ? undefined : waiting
  const over = live?.shown.at === "over" ? live.shown.reason : undefined
  const shut = gone || over !== undefined
  const away = live?.shown.at === "shared" && live.shown.status === "away"
  const isTogether = live?.shown.at === "shared" && live.shown.status === "together"
  const [liveText, setLiveText] = useState<string>()
  const [people, setPeople] = useState(nobody)
  const mayEdit =
    kind === "document" &&
    !gone &&
    (live === undefined ? editable || draft !== undefined : offersEditing(live.shown))
  const editing = mayEdit && (choices.mode === "editing" || draft !== undefined)
  const [refused, setRefusal] = useState<ArtifactRefusal | "unknown">()
  const refusal = draft && refused
  const [commentDraft, setCommentDraft] = useState<CommentDraft>()
  const [hovered, setHovered] = useState<string>()
  const [pending, setPending] = useState<string>()
  const editor = useRef<Editor>(null)
  const shownFile = useMemo(
    () => (heldVersion ? fileOfVersion(heldVersion) : file),
    [file, heldVersion],
  )
  const shownText = shut
    ? undefined
    : live
      ? (liveText ?? text)
      : editing
        ? (draft?.text ?? text)
        : text
  const isNewestText =
    shownText !== text || heldVersion?.digest === artifactShown.version?.digest
  const titleText =
    kind === "document" && isTitledByText(artifactShown.named, file) && isNewestText
      ? shownText
      : undefined
  const firstLine = useMemo(
    () => (titleText === undefined ? undefined : firstLineOf(titleText)),
    [titleText],
  )
  const isTitledHere = titleText !== undefined
  const known: { readonly name: string; readonly title?: string } = version ??
    file ?? { name: "" }
  const title = artifactTitleOf(isTitledHere ? titled(known, firstLine) : known)
  titleNow.current = title
  const listed = useMemo(
    () =>
      artifactShown.version && isTitledHere
        ? titled(artifactShown.version, firstLine)
        : artifactShown.version,
    [artifactShown.version, isTitledHere, firstLine],
  )
  const newest = useMemo(() => listed && fileOfVersion(listed), [listed])
  const about = useMemo(
    () => (isTogether ? namedDoc(listed, madeIn) : undefined),
    [isTogether, listed, madeIn],
  )
  useKeepName(liveDocs, key, about)
  const shownBase = editing && draft ? draftBase(draft) : heldBase(heldVersion, text)
  const saving = useSaveShown(
    artifactHolder(key),
    shut ? undefined : shownFile,
    shownText === text ? undefined : shownText,
  )
  const loadedText = useRef<string | undefined>(undefined)
  const loadedBaseRef = useRef<ArtifactBase | undefined>(undefined)
  const committedVersion = useRef<number | undefined>(undefined)
  useEffect(() => {
    committedVersion.current = undefined
  }, [gatewayId, artifactId])

  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const rememberLoaded = useCallback((loaded: string, base: ArtifactBase | undefined) => {
    loadedText.current = loaded
    loadedBaseRef.current = base
  }, [])
  const edit = useCallback(
    (next: string) => {
      if (live) {
        setLiveText(next)
        return
      }
      loadedText.current = next
      const base = loadedBaseRef.current
      if (!drafts || !base || !editing) return
      drafts.edit(key, base, next)
    },
    [drafts, editing, key, live],
  )
  const commit = useCallback(
    async function commitOnce(cause: "done" | "close", again = false): Promise<void> {
      if (!drafts) return
      if (!again && !live && editing && editor.current) {
        const latest = editor.current.getMarkdown()
        if (latest !== loadedText.current) {
          loadedBaseRef.current ??= shownBase
          edit(latest)
        }
      }
      const outcome = await drafts.commit(key, cause)
      if (!mounted.current) return
      if (outcome.kind === "committed") {
        committedVersion.current = outcome.version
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
    [drafts, edit, editing, key, live, onChoices, reread, shownBase],
  )
  const committing = useRef(commit)
  committing.current = commit
  useEffect(() => () => queueMicrotask(() => void committing.current("close")), [])

  useEffect(() => {
    if (!editing || !draft || draft.phase === "conflict") return
    if (loadedText.current === undefined || loadedText.current === draft.text) return
    loadedText.current = draft.text
    loadedBaseRef.current = draftBase(draft)
    editor.current?.replaceMarkdown?.(draft.text)
  }, [editing, draft])

  useEffect(() => {
    if (live || editing || shownText === undefined) return
    if (
      committedVersion.current !== undefined &&
      (heldVersion === undefined || heldVersion.version < committedVersion.current)
    )
      return
    committedVersion.current = undefined
    loadedBaseRef.current = shownBase
    if (loadedText.current === undefined || loadedText.current === shownText) return
    loadedText.current = shownText
    editor.current?.replaceMarkdown?.(shownText)
  }, [live, editing, heldVersion, shownText, shownBase])

  const readHeld = useReadHeldFile(artifactHolder(key))
  const placeInNewest = useCallback(
    async (wanted: ArtifactAnchor): Promise<SavedForComment> => {
      if (!source || !readHeld) return { refused: "unavailable" }
      try {
        const { version } = await source.newest(key)
        const blob = await readHeld(version, new AbortController().signal)
        const text = artifactTextOf(await blob.arrayBuffer())
        const anchor = anchorNow(text, wanted, artifactBounds)
        return anchor
          ? { version: version.version, anchor }
          : { refused: "quote-changed" }
      } catch {
        return { refused: "stale-version" }
      }
    },
    [key, readHeld, source],
  )
  const saveVersion = live?.saveVersion
  const saveForComment = useCallback(
    async (wanted: ArtifactAnchor, again = false): Promise<SavedForComment> => {
      const typed = saveVersion
        ? editor.current?.getMarkdown()
        : drafts?.current(key)?.text
      const anchor =
        typed === undefined && !saveVersion
          ? wanted
          : anchorNow(typed ?? "", wanted, artifactBounds)
      if (!anchor) return { refused: "quote-changed" }
      if (saveVersion) {
        const saved = await saveVersion()
        return "refused" in saved
          ? { refused: notSavedRefusals[saved.refused] }
          : placeInNewest(anchor)
      }
      if (!drafts || !source) return { refused: "unavailable" }
      const outcome = await drafts.commit(key, "interval")
      switch (outcome.kind) {
        case "committed":
          reread()
          return placeInNewest(anchor)
        case "unchanged":
          return placeInNewest(anchor)
        case "refused":
          return { refused: outcome.refusal }
        case "merged":
          return again ? { refused: "stale-version" } : saveForComment(anchor, true)
        default:
          return { refused: "stale-version" }
      }
    },
    [drafts, key, placeInNewest, reread, saveVersion, source],
  )
  const post = useCallback(
    async (post: CommentPost): Promise<ArtifactRefusal | undefined> => {
      const shown = heldVersion ?? version
      if (!shown) return "unavailable"
      let about = post.version ?? shown.version
      let anchor = post.anchor
      const save = async () => {
        if (!post.unsaved) return undefined
        if (!anchor) return "quote-not-found"
        const saved = await saveForComment(anchor)
        if ("refused" in saved) return saved.refused
        about = saved.version
        anchor = saved.anchor
        return undefined
      }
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
        const notSaved = await save()
        if (notSaved) {
          setPendingRows((rows) => pendingRefused(rows, id))
          return notSaved
        }
        const answer = post.replyTo
          ? await source.reply(key, id, post.replyTo, post.text)
          : await source.comment(key, id, {
              version: about,
              ...(anchor ? { anchor } : {}),
              text: post.text,
            })
        if ("refused" in answer) {
          setPendingRows((rows) => pendingRefused(rows, id))
          return post.unsaved && answer.refused === "unavailable"
            ? "stale-version"
            : answer.refused
        }
        setPendingRows((rows) => pendingAcknowledged(rows, id, answer.change))
        acknowledge(answer.change)
        commentId = post.replyTo ?? answer.commentId
      } else {
        const notSaved = await save()
        if (notSaved) return notSaved
      }
      if (post.ask && sessionId)
        await dispatch(
          sendMessage({
            sessionId,
            initiator: "person",
            text: post.text,
            artifact: {
              artifactId,
              version: about,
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
      saveForComment,
      sessionId,
      source,
      version,
    ],
  )

  const noteNotSent = useCallback(
    (words: string, refusal: ArtifactRefusal) =>
      void raise(commentNotSent(titleNow.current, refusal, words)),
    [raise],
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
      const selected = editor.current?.getSelectionSource()
      const now = editor.current?.getMarkdown()
      const loaded = editing ? (draft?.text ?? text) : text
      const source = selected && !live ? loaded : (now ?? loaded)
      const span =
        selected ??
        (live || source === undefined || source === text
          ? undefined
          : onlySpanOf(source, wanted.quote ?? ""))
      const place =
        source !== undefined && text !== undefined && span
          ? commentPlace(source, text, span, artifactBounds)
          : undefined
      const version = heldVersion?.version
      if (!place) {
        const isMissing = !!wanted.quote && source !== undefined && source !== text
        return isMissing ? { ...wanted, unsaved: true } : { ...wanted, version }
      }
      const relpos = span ? live?.encodeAnchor(span) : undefined
      const anchor = relpos ? { ...place.anchor, ...relpos } : place.anchor
      const at = { ...wanted, anchor, quote: anchor.quote }
      return place.in === "saved" ? { ...at, version } : { ...at, unsaved: true }
    },
    [draft, editing, heldVersion, live, text],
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
      if (!comment.anchor || shownText === undefined) return []
      const source = live ? (editor.current?.getMarkdown() ?? shownText) : shownText
      const span =
        live?.resolveAnchor(comment.anchor) ?? spanOfAnchor(source, comment.anchor)
      if (!span) return []
      const range = editor.current?.getSourceDomRange(span)
      if (range) return [range]
      const content =
        pane.current?.querySelector(".artifact-markdown .nessa-document-content") ?? null
      const seen = content ? findText(content, comment.anchor.quote) : []
      return seen.length === 1 ? seen : []
    },
    [live, shownText],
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
      {commentsOffered && !shut ? (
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
      {mayEdit ? (
        <IconAction
          action="edit"
          label={editing ? "Done editing" : "Edit"}
          pressed={editing}
          onClick={() => {
            if (!editing) onChoices({ mode: "editing" })
            else if (live) onChoices({ mode: "viewing" })
            else void commit("done")
          }}
        >
          <PenLine />
        </IconAction>
      ) : null}
      {live && !shut && !away ? (
        <DocumentPeople
          people={people}
          data-artifact-people=""
          onShowPerson={(person) => editor.current?.showPerson?.(person)}
        />
      ) : null}
      {file && !shut ? (
        <ShareAction name={title} onLeave={() => dispatch(closeView())} />
      ) : null}
      {file && !shut && (shownText !== undefined || saving.save) ? (
        <ShareMenu kind={kind} text={shownText} {...saving} />
      ) : null}
    </>
  )

  const writer = appWriterNote(heldVersion)
  const linking =
    live?.shown.at === "opening" && editing
      ? "Connecting…"
      : away
        ? "Reconnecting…"
        : undefined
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
  ) : linking !== undefined ? (
    <span className="artifact-toolbar-note artifact-live-note" role="status">
      {linking}
    </span>
  ) : writer !== undefined && !live ? (
    <span className="artifact-toolbar-note" data-artifact-writer="app">
      {writer}
    </span>
  ) : null

  const railShown =
    !shut && choices.comments && (commentsOffered || commentDraft?.ask === true)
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
      data-artifact-live={live?.shown.at}
    >
      {gone ? (
        <p className="artifact-pane-note">This was deleted.</p>
      ) : over ? (
        <p className="artifact-pane-note">{overNote(over)}</p>
      ) : failed && !live ? (
        <p className="artifact-pane-note">This file is not held here any more.</p>
      ) : (shownText === undefined && !(live && failed)) || !loaded ? null : !live &&
        draft?.phase === "conflict" &&
        draft.merge ? (
        <ArtifactMerge
          merge={draft.merge}
          agent={agent}
          onSettle={(index, choice) => {
            drafts?.settle(key, index, choice)
            if (drafts?.current(key)?.phase === "editing") void commit("done")
          }}
        />
      ) : kind === "document" || shownText === undefined ? (
        <MarkdownArtifact
          key={live ? `live:${openedAt.current}` : `plain:${gatewayId}:${artifactId}`}
          text={shownText ?? ""}
          base={shownBase}
          session={live?.session}
          onPeople={setPeople}
          writtenBy={writtenBy}
          editing={editing}
          editor={editor}
          onChange={edit}
          onOpenLink={openLink}
          onLoaded={rememberLoaded}
          onComment={openComments}
          asksOffered={isListed}
          commentsOffered={commentsOffered}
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
      ) : kind === "investigation" ? (
        <InvestigationArtifact
          text={shownText}
          onOpenLink={openLink}
          onAsk={isListed ? askInChat : undefined}
          isRunning={isRunning}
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
          onNotSent={noteNotSent}
          onResolve={resolve}
          quotable={kind === "document"}
          offered={!gone}
          asksOffered={isListed}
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
  investigation: "Copy JSON",
  file: "Copy text",
}

const copyFailure = {
  key: "artifact:copy",
  title: "Couldn’t copy it",
  body: "Your computer didn’t let Nessa use the clipboard. Try again.",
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

export function headingsOf(text: string | undefined): readonly Heading[] {
  if (!text) return []
  const headings: Heading[] = []
  let fence: { readonly char: string; readonly len: number } | undefined
  for (const line of text.split(/\r?\n/)) {
    const open = /^\s{0,3}(`{3,}|~{3,})/.exec(line)
    if (open) {
      const marks = open[1] ?? ""
      if (!fence) {
        fence = { char: marks[0] ?? "`", len: marks.length }
        continue
      }
      if (
        marks[0] === fence.char &&
        marks.length >= fence.len &&
        /^\s{0,3}(?:`{3,}|~{3,})\s*$/.test(line)
      ) {
        fence = undefined
      }
      continue
    }
    if (fence) continue
    const matched = /^(#{1,3})\s+(.+)$/.exec(line)
    if (!matched) continue
    const [, marks = "", heading = ""] = matched
    const plain = plainHeadingText(heading)
    if (plain) headings.push({ level: marks.length, text: plain })
  }
  return headings
}

function plainHeadingText(raw: string): string {
  let out = raw.trim().replace(/\s+#+\s*$/, "")
  out = out.replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
  out = out.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
  out = out.replace(/`+([^`]+)`+/g, "$1")
  out = out.replace(/(\*\*|__|~~)(.+?)\1/g, "$2")
  out = out.replace(/(^|[^\w\\])([*_])([^\s*_](?:.*?[^\s*_])?)\2(?=[^\w]|$)/g, "$1$3")
  out = out.replace(/\\([\\`*_{}[\]()#+\-.!~])/g, "$1")
  return out.trim()
}

function heldBase(
  version: ArtifactVersion | undefined,
  text: string | undefined,
): ArtifactBase | undefined {
  return version && text !== undefined
    ? { version: version.version, mimeType: version.mediaType, text }
    : undefined
}

function MarkdownArtifact({
  text,
  base,
  session,
  onPeople,
  writtenBy,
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
  session: DocSession | undefined
  onPeople: (people: readonly LivePerson[]) => void
  writtenBy: string | undefined
  editing: boolean
  editor: RefObject<Editor | null>
  onOpenLink: (url: string) => void
  onChange: (text: string) => void
  onLoaded: (text: string, base: ArtifactBase | undefined) => void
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
    onLoaded(initial, loadedBase)
  }, [initial, loadedBase, onLoaded])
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
    let cursor = 0
    return headings.map((heading) => {
      for (let i = cursor; i < found.length; i += 1) {
        if (found[i]?.textContent?.trim() === heading.text) {
          cursor = i + 1
          return found[i]
        }
      }
      return found.find((node) => node.textContent?.trim() === heading.text)
    })
  }, [headings])
  useEffect(() => {
    let chosen: number | undefined
    let frame: number | undefined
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
    const scheduleTrack = () => {
      if (chosen !== undefined || frame !== undefined) return
      frame = requestAnimationFrame(() => {
        frame = undefined
        track()
      })
    }
    const settle = () => {
      chosen = undefined
    }
    const release = () => {
      if (chosen === undefined) return
      chosen = undefined
      scheduleTrack()
    }
    track()
    root.addEventListener("scroll", scheduleTrack, { passive: true })
    root.addEventListener("scrollend", settle)
    root.addEventListener("wheel", release, { passive: true })
    root.addEventListener("touchmove", release, { passive: true })
    root.addEventListener("keydown", release)
    return () => {
      if (frame !== undefined) cancelAnimationFrame(frame)
      root.removeEventListener("scroll", scheduleTrack)
      root.removeEventListener("scrollend", settle)
      root.removeEventListener("wheel", release)
      root.removeEventListener("touchmove", release)
      root.removeEventListener("keydown", release)
    }
  }, [nodes, onCurrent, goTo])
  const shared = {
    className: "artifact-document",
    readOnly: !editing,
    outlineWriter: writtenBy,
    onMarkdownChange: (next: string) => onChange(next),
    onOpenLink: (href: string) => {
      try {
        const url = new URL(href)
        if (["https:", "http:", "mailto:"].includes(url.protocol)) onOpenLink(url.href)
      } catch {
        return
      }
    },
    label: "Artifact text",
    toolbarEnd: asksOffered ? (
      <DocumentToolButton
        wide
        label="Ask agent"
        className="artifact-ask-tool"
        onClick={() => onComment({ ask: true })}
      >
        <Sparkle />
        Ask agent
      </DocumentToolButton>
    ) : undefined,
  }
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
        {session ? (
          <LiveDocumentEditor
            {...shared}
            renderImage={agentDocumentImage}
            ref={editor as RefObject<LiveDocumentEditorHandle | null>}
            session={session}
            markdown={initial}
            onPeople={onPeople}
          />
        ) : (
          <DocumentEditor
            {...shared}
            renderImage={agentDocumentImage}
            ref={editor as RefObject<DocumentEditorHandle | null>}
            defaultMarkdown={initial}
          />
        )}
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
  kind,
  text,
  saving,
  save,
}: {
  kind: ArtifactKind
  text: string | undefined
} & SavingFile) {
  const { publish } = useCloudSources()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const notSaved = saving.state === "failed" ? "Not saved · Try again" : undefined
  const copy = (words: string) =>
    void writeClipboardText(words).then(
      () => resolve(copyFailure.key),
      () => raise(copyFailure),
    )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Tooltip side="bottom">
          <Button
            variant="ghost"
            size="icon"
            label={notSaved ?? (publish ? "Copy or save" : "Share")}
            className="artifact-action"
            data-artifact-action="share"
          >
            {publish ? <Download /> : <Share />}
          </Button>
        </Tooltip>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={6} className="artifact-menu">
        {text !== undefined ? (
          <DropdownMenuItem onSelect={() => copy(text)}>
            <Copy />
            {copyLabels[kind]}
          </DropdownMenuItem>
        ) : null}
        {save ? (
          <DropdownMenuItem disabled={saving.state === "saving"} onSelect={save}>
            <Download />
            {notSaved ?? "Save as file…"}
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
