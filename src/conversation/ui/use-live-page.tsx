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
} from "react"
import type { KeptPages } from "../application/kept-pages"
import { pageIn, type LivePage, type PageStanding } from "../application/live-page"
import type { PageFile } from "../model/agent-view"
import type { HeldFile } from "../model/held-files"
import "./page-card.css"

export const MADE_BY = "Made by the agent"

export type PageLeft = "took-keys" | "broken"

export type PageFrame = ComponentType<{
  html: string
  title: string
  onLeft: (why: PageLeft) => void
}>

export type PageReader = (
  page: { readonly sessionId?: string; readonly artifactId: string },
  file: HeldFile,
  signal: AbortSignal,
) => Promise<Blob>

export type AgentPages = {
  readonly live: LivePage
  readonly Frame: PageFrame
  readonly read: PageReader
  readonly kept?: KeptPages
}

export const AgentPagesContext = createContext<AgentPages | undefined>(undefined)

export const AgentPagesProvider = AgentPagesContext.Provider

const unwatchedPage: PageStanding = { kind: "refused" }
const unwatched = () => () => undefined

function usePageText(
  read: PageReader | undefined,
  sessionId: string | undefined,
  artifactId: string,
  file: Pick<PageFile, "digest" | "size">,
  isOpen: boolean,
) {
  const { digest, size } = file
  const [text, setText] = useState<string>()
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (!isOpen || text !== undefined || failed) return
    if (!read) return setFailed(true)
    const reading = new AbortController()
    read(
      { artifactId, ...(sessionId !== undefined && { sessionId }) },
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
  useLayoutEffect(() => live.here(mount), [live, mount])
  useOnceGone(useCallback(() => live.left(mount), [live, mount]))
  return html === undefined ? null : <Frame html={html} title={title} onLeft={onLeft} />
}

const restingWords: Readonly<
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
  "took-keys": { says: "It kept taking the keyboard", button: "Open" },
}

type PageAt = {
  readonly place: string
  readonly artifactId: string
  readonly file: Pick<PageFile, "digest" | "size">
  readonly sessionId?: string
  readonly opens: "offered" | "visited" | "asked"
}

export function useLivePage({ place, artifactId, file, sessionId, opens }: PageAt) {
  const pages = useContext(AgentPagesContext)
  const live = pages?.live
  const name = pageIn(`${artifactId}:${file.digest}`, place)
  const standing = useSyncExternalStore(live?.subscribe ?? unwatched, () =>
    live ? live.standing(name) : unwatchedPage,
  )
  const isOpen = standing.kind === "opening" || standing.kind === "shown"
  const { text, failed, again } = usePageText(
    pages?.read,
    sessionId,
    artifactId,
    file,
    isOpen,
  )
  useLayoutEffect(() => {
    if (opens === "offered") live?.offer(name)
    if (opens === "visited") live?.visit(name)
  }, [live, name, opens])
  useOnceGone(useCallback(() => live?.away(name), [live, name]))
  useEffect(() => {
    if (failed) live?.close(name)
  }, [live, name, failed])
  const [left, setLeft] = useState<PageLeft>()
  const box = useRef<HTMLElement>(null)
  const wasPressed = useRef(false)
  useEffect(() => {
    if (!isOpen || !wasPressed.current) return
    wasPressed.current = false
    box.current?.focus({ preventScroll: true })
  }, [isOpen])

  const open = () => {
    wasPressed.current = true
    setLeft(undefined)
    again()
    live?.tryAgain(name)
  }
  if (standing.kind !== "opening" && standing.kind !== "shown") {
    const { kind } = standing
    const why = failed ? "refused" : kind === "closed" ? (left ?? kind) : kind
    return { box, rests: { why, ...restingWords[why], open: live && open } } as const
  }
  const stage = (title: string) => (
    <>
      {pages && standing.kind === "shown" ? (
        <OpenPage
          key={standing.mount}
          live={pages.live}
          mount={standing.mount}
          Frame={pages.Frame}
          html={text}
          title={title}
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
    </>
  )
  return { box, kind: standing.kind, stage } as const
}
