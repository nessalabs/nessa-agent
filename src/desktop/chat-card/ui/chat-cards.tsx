import {
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { createPortal } from "react-dom"
import { useNow } from "../../../clock"
import { ShownBoundary } from "../../../conversation"
import { useFeature } from "../../app-mode"
import { useBrowserOverlay } from "../../browser/browser-runtime"
import { useGithubOpenUrl } from "../../github-issues/ui/github-issues-context"
import { statusWords } from "../../issues/model/project-chats"
import { openSettings } from "../../settings"
import { openView } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  selectAnswerableDecisions,
  selectSession,
  selectTranscript,
} from "../../workspace/adapters/store/selectors"
import { sessionTime } from "../../workspace/model/time-labels"
import { publishedKeys } from "../../workspace/ui/chrome/chat-context"
import { placeBeside } from "../adapters/anchor-place"
import { watchChatCards, type PointedChat } from "../adapters/watch-chat-cards"
import { cardRows } from "../model/card-rows"
import type { CardPlace } from "../model/chat-card-place"
import { emptyBook, factsOf, type ChatFacts } from "../model/chat-facts"
import { ChatCard, type ChatCardAct } from "./chat-card"
import { ChatFactsContext } from "./chat-card-facts"

export function ChatCards() {
  const [shown, setShown] = useState<PointedChat | null>(null)
  const watch = useRef<ReturnType<typeof watchChatCards> | null>(null)
  useEffect(() => {
    const watching = watchChatCards(setShown)
    watch.current = watching
    return watching.stop
  }, [])
  return shown
    ? createPortal(
        <ShownBoundary key={shown.key} of={shown} what="card" failed={() => null}>
          <PointedChatCard shown={shown} onDone={() => watch.current?.close()} />
        </ShownBoundary>,
        shown.anchor.closest("[data-surface]") ?? document.body,
      )
    : null
}

const nothingRead = () => () => {}
const nothingKnown = factsOf(emptyBook, "")

function useChatFacts(sessionId: string): ChatFacts {
  const reads = useContext(ChatFactsContext)
  useEffect(() => reads?.rest(sessionId), [reads, sessionId])
  return useSyncExternalStore(reads?.subscribe ?? nothingRead, () =>
    reads ? reads.get(sessionId) : nothingKnown,
  )
}

function PointedChatCard({ shown, onDone }: { shown: PointedChat; onDone: () => void }) {
  const { sessionId } = shown
  const dispatch = useWorkspaceDispatch()
  const openUrl = useGithubOpenUrl()
  const names = useFeature("branch-names")
  const now = useNow(30_000)
  const session = useWorkspaceSelector((root) => selectSession(root, sessionId))
  const published = useWorkspaceSelector(
    (root) => selectTranscript(root, sessionId)?.published,
  )
  const asked = useWorkspaceSelector((root) =>
    selectAnswerableDecisions(root).find((each) => each.sessionId === sessionId),
  )
  const facts = useChatFacts(sessionId)
  const rows = useMemo(() => {
    const made = publishedKeys(published ?? []).map(({ file, key }) => ({
      file: key,
      name: file.title ?? file.name,
    }))
    return cardRows(facts, { names, made })
  }, [facts, names, published])
  const card = useRef<HTMLDivElement>(null)
  const cardId = useId()
  const [place, setPlace] = useState<CardPlace | null>(null)
  const question = asked?.page?.message ?? asked?.ask.question
  useLayoutEffect(() => {
    if (card.current) setPlace(placeBeside(shown, card.current))
  }, [shown, rows, question, session?.title])
  useBrowserOverlay(place !== null, place ? `${place.x} ${place.y} ${rows.length}` : "")
  useEffect(() => {
    const { anchor } = shown
    const described = anchor.getAttribute("aria-describedby")
    anchor.setAttribute("aria-describedby", cardId)
    anchor.setAttribute("data-chat-carded", "")
    return () => {
      anchor.removeAttribute("data-chat-carded")
      if (described === null) anchor.removeAttribute("aria-describedby")
      else anchor.setAttribute("aria-describedby", described)
    }
  }, [shown, cardId])
  const inList = shown.place === "pointer"
  if (!session || (inList && rows.length === 0)) return null
  const act = (chosen: ChatCardAct) => {
    onDone()
    switch (chosen.kind) {
      case "changes":
        return dispatch(openView({ kind: "changes", sessionId }))
      case "file":
        return dispatch(openView({ kind: "outputs", sessionId, file: chosen.file }))
      case "pull":
        return openUrl(chosen.url)
      case "connect":
        return openSettings("accounts", chosen.gateway)
    }
  }
  const state =
    session.status !== "idle"
      ? { words: statusWords[session.status], needsYou: session.status === "needs-you" }
      : session.updatedAt > 0
        ? { words: sessionTime(session.updatedAt, now), needsYou: false }
        : null
  return (
    <ChatCard
      ref={card}
      id={cardId}
      title={session.title.trim() || "New chat"}
      state={state}
      question={inList ? undefined : question}
      rows={rows}
      place={place}
      instant={shown.instant}
      onAct={act}
    />
  )
}
