import {
  createContext,
  memo,
  useContext,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { ReactReduxContext } from "react-redux"
import type { TurnPlace } from "../../../model/chat-address"
import type { SessionSummary } from "../../model/workspace-index"
import { openBeside, openSession } from "../../adapters/store/commands"
import { chatIdsIn } from "../../model/chat-id"
import { chatSpokenOf } from "../../application/workspace-state"
import type { DesktopStore } from "../../../store"
import { AgentTile } from "../chrome/agent-tile"
import "./chat-pill.css"

export const ChatPill = memo(function ChatPill({
  sessionId,
  still = false,
}: {
  sessionId: string
  still?: boolean
}) {
  const store = useOptionalStore()
  const chats = useChats()
  const session = Object.hasOwn(chats, sessionId)
    ? (chats[sessionId] as SessionSummary)
    : undefined
  if (!session)
    return (
      <span className="workspace-chat-pill" data-gone title="This chat is no longer here">
        <span className="workspace-chat-pill-title">A chat that’s gone</span>
      </span>
    )
  if (still)
    return (
      <span className="workspace-chat-pill" data-chat-pill={sessionId} data-still>
        <AgentTile model={session.model} size={14} />
        <span className="workspace-chat-pill-title">{session.title}</span>
      </span>
    )
  return (
    <button
      type="button"
      className="workspace-chat-pill"
      data-chat-pill={sessionId}
      title={`Open ${session.title}`}
      onClick={() => store?.dispatch(openSession({ sessionId }))}
    >
      <AgentTile model={session.model} size={14} />
      <span className="workspace-chat-pill-title">{session.title}</span>
    </button>
  )
})

const none: Readonly<Record<string, SessionSummary>> = {}
const unsubscribe = () => () => {}

function useOptionalStore(): DesktopStore | null {
  return (useContext(ReactReduxContext)?.store as DesktopStore | undefined) ?? null
}

function useChats(): Readonly<Record<string, SessionSummary>> {
  const store = useOptionalStore()
  return useSyncExternalStore(store ? store.subscribe : unsubscribe, () =>
    store ? store.getState().workspace.sessions : none,
  )
}

export const WrittenIn = createContext("")

export function useNamedChat(id: string): SessionSummary | undefined {
  const store = useOptionalStore()
  const writtenIn = useContext(WrittenIn)
  return useSyncExternalStore(store ? store.subscribe : unsubscribe, () =>
    store ? chatSpokenOf(store.getState().workspace, writtenIn, id) : undefined,
  )
}

export function ProseChatId({ id, still = false }: { id: string; still?: boolean }) {
  const named = useNamedChat(id)
  return named ? <ChatPill sessionId={named.id} still={still} /> : <>{id}</>
}

export function ChatLink({
  chatId,
  turn,
  address,
  children,
}: {
  chatId: string
  turn?: TurnPlace
  address: string
  children: ReactNode
}) {
  const store = useOptionalStore()
  const session = useNamedChat(chatId)
  if (!session) return <>{children}</>
  const { id: sessionId, title, model } = session
  return (
    <a
      className="workspace-chat-link"
      data-chat-link={sessionId}
      href={address}
      title={title}
      draggable={false}
      onClick={(event) => {
        event.preventDefault()
        store?.dispatch(
          event.metaKey || event.ctrlKey
            ? openBeside({ sessionId, turn })
            : openSession({ sessionId, turn }),
        )
      }}
      onAuxClick={(event) => event.preventDefault()}
    >
      <span className="workspace-chat-link-agent">
        <AgentTile model={model} size={14} />
      </span>
      {children}
    </a>
  )
}

export function WithChats({ text, still = false }: { text: string; still?: boolean }) {
  const parts: ReactNode[] = []
  let at = 0
  for (const match of text.matchAll(chatIdsIn)) {
    const id = match[0]
    const index = match.index ?? 0
    if (index > at) parts.push(text.slice(at, index))
    parts.push(<ProseChatId key={index} id={id} still={still} />)
    at = index + id.length
  }
  if (parts.length === 0) return <>{text}</>
  if (at < text.length) parts.push(text.slice(at))
  return <>{parts}</>
}
