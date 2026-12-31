import { AppWindow } from "lucide-react"
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ComponentType,
  type ReactNode,
} from "react"
import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import type { LivePage, PageStanding } from "../application/live-page"
import type { HeldFile } from "../model/held-files"
import {
  pressedLabel,
  type AgentView,
  type AgentViewAction,
  type PageAsk,
  type PageFile,
} from "../model/agent-view"
import { ViewActions } from "./view-actions"
import "./page-card.css"

const MADE_BY = "Made by the agent"

export type PageLeft = "took-keys" | "broken"

export type PageFrame = ComponentType<{
  html: string
  title: string
  onLeft: (why: PageLeft) => void
}>

export type PageReader = (
  page: { readonly sessionId: string; readonly artifactId: string },
  file: HeldFile,
  signal: AbortSignal,
) => Promise<Blob>

export type AgentPages = {
  readonly live: LivePage
  readonly Frame: PageFrame
  readonly read: PageReader
}

const AgentPagesContext = createContext<AgentPages | undefined>(undefined)

export const AgentPagesProvider = AgentPagesContext.Provider

const unwatchedPage: PageStanding = { kind: "refused" }
const unwatched = () => () => undefined

function usePageText(
  read: PageReader | undefined,
  sessionId: string | undefined,
  artifactId: string,
  file: PageFile,
  isOpen: boolean,
) {
  const { digest, size } = file
  const [text, setText] = useState<string>()
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (!isOpen || text !== undefined || failed) return
    if (!read || !sessionId) return setFailed(true)
    const reading = new AbortController()
    read(
      { sessionId, artifactId },
      { digest, size, mediaType: "text/html" },
      reading.signal,
    )
      .then((bytes) => bytes.text())
      .then(
        (words) => reading.signal.aborted || setText(words),
        () => reading.signal.aborted || setFailed(true),
      )
    return () => reading.abort()
  }, [read, sessionId, artifactId, digest, size, isOpen, text, failed])
  return { text, failed, again: () => setFailed(false) }
}

function useOnceGone(gone: () => void) {
  const isHere = useRef(false)
  useEffect(() => {
    isHere.current = true
    return () => {
      isHere.current = false
      queueMicrotask(() => {
        if (!isHere.current) gone()
      })
    }
  }, [gone])
}

function OpenPage({
  live,
  mount,
  Frame,
  html,
  title,
  onLeft,
}: { live: LivePage; mount: number; html: string | undefined } & Pick<
  AgentPages,
  "Frame"
> & {
    title: string
    onLeft: (why: PageLeft) => void
  }) {
  useOnceGone(useCallback(() => live.left(mount), [live, mount]))
  return html === undefined ? null : <Frame html={html} title={title} onLeft={onLeft} />
}

const resting: Readonly<
  Record<
    Exclude<PageStanding["kind"], "opening" | "shown"> | PageLeft,
    { says: string; button: string }
  >
> = {
  closed: { says: MADE_BY, button: "Open" },
  stopped: { says: "This page stopped responding", button: "Try again" },
  full: { says: "There is too much unsent text to open a page", button: "Try again" },
  refused: { says: "This page could not open", button: "Try again" },
  broken: { says: "This page could not open", button: "Try again" },
  "took-keys": { says: "Closed because it kept taking the keyboard", button: "Open" },
}

type PageCardProps = {
  view: AgentView
  page: PageAsk
  file: PageFile
  sessionId: string | undefined
  opensPage: boolean
  pressing: string | undefined
  disabled: boolean
  onPress: (action: AgentViewAction, turnId: string) => void
}

const tile = (
  <MiniViewTile className="agent-view-tile">
    <AppWindow />
  </MiniViewTile>
)

export function PageCard(props: PageCardProps) {
  const { view, page, file } = props
  if (view.state === "open") return <OpenPageCard key={file.digest} {...props} />
  const chosen = pressedLabel(view)
  return (
    <PageNote
      view={view}
      title={page.title}
      detail={chosen === undefined ? MADE_BY : `You chose ${chosen}`}
    />
  )
}

function PageNote({
  view,
  title,
  why,
  detail,
  action,
}: {
  view: AgentView
  title: string
  why?: string
  detail: ReactNode
  action?: ReactNode
}) {
  return (
    <MiniViewNote
      data-view={view.viewId}
      data-view-state={view.state}
      data-page={why}
      className="agent-view-card page-card-note"
      leading={tile}
      title={
        <span className="agent-view-title" title={title}>
          {title}
        </span>
      }
      detail={detail}
      action={action}
    />
  )
}

function OpenPageCard({
  view,
  page,
  file,
  sessionId,
  opensPage,
  pressing,
  disabled,
  onPress,
}: PageCardProps) {
  const pages = useContext(AgentPagesContext)
  const live = pages?.live
  const name = `${view.viewId}:${file.digest}`
  const standing = useSyncExternalStore(live?.subscribe ?? unwatched, () =>
    live ? live.standing(name) : unwatchedPage,
  )
  const isOpen = standing.kind === "opening" || standing.kind === "shown"
  const { text, failed, again } = usePageText(
    pages?.read,
    sessionId,
    page.artifactId,
    file,
    isOpen,
  )
  useLayoutEffect(() => {
    if (opensPage) live?.offer(name)
  }, [live, name, opensPage])
  useOnceGone(useCallback(() => live?.away(name), [live, name]))
  useEffect(() => {
    if (failed) live?.close(name)
  }, [live, name, failed])
  const [left, setLeft] = useState<PageLeft>()
  const card = useRef<HTMLElement>(null)
  const wasPressed = useRef(false)
  useEffect(() => {
    if (!isOpen || !wasPressed.current) return
    wasPressed.current = false
    card.current?.focus({ preventScroll: true })
  }, [isOpen])

  if (standing.kind !== "opening" && standing.kind !== "shown") {
    const { kind } = standing
    const why = failed ? "refused" : kind === "closed" ? (left ?? kind) : kind
    const { says, button } = resting[why]
    return (
      <PageNote
        view={view}
        title={page.title}
        why={why}
        detail={why === "closed" ? says : <span role="status">{says}</span>}
        action={
          live ? (
            <MiniViewAction
              size="small"
              onClick={() => {
                wasPressed.current = true
                setLeft(undefined)
                again()
                live.tryAgain(name)
              }}
            >
              {button}
            </MiniViewAction>
          ) : null
        }
      />
    )
  }
  return (
    <MiniView
      ref={card}
      tabIndex={-1}
      label={page.title}
      data-view={view.viewId}
      data-view-state={view.state}
      data-page={standing.kind}
      className="agent-view-card agent-view page-card"
    >
      <header className="agent-view-to">
        {tile}
        <span className="agent-view-name nessa-text-5">
          <span>{page.title}</span>
          <span className="agent-view-subject">{MADE_BY}</span>
        </span>
      </header>
      <div className="page-card-frame" data-height={page.height}>
        {pages && standing.kind === "shown" ? (
          <OpenPage
            key={standing.mount}
            live={pages.live}
            mount={standing.mount}
            Frame={pages.Frame}
            html={text}
            title={page.title}
            onLeft={(why) => {
              setLeft(why)
              pages.live.close(name)
            }}
          />
        ) : null}
        {standing.kind === "opening" || text === undefined ? (
          <p role="status" className="page-card-opening nessa-text-3">
            Opening
          </p>
        ) : null}
      </div>
      <ViewActions
        actions={view.actions}
        pressing={pressing}
        disabled={disabled}
        onChoose={(action) => onPress(action, crypto.randomUUID())}
      />
    </MiniView>
  )
}
