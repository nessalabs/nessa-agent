import { useEffect, useEffectEvent, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { formatFileSize } from "@nessa-ui/react/file-preview"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { useNow } from "../../../clock"
import { useOwnProjects } from "../../issues/ui/own-projects"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { QuietNote } from "../../ui/quiet-note"
import {
  acceptHandover,
  askOrEnd,
  declineHandover,
  lookForAsks,
  openSession,
} from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  selectHandoverDesk,
  selectHandoverSaid,
  selectIsOpenHere,
  selectSession,
} from "../../workspace/adapters/store/selectors"
import {
  handedAround,
  noteOn,
  standing,
  toldAs,
  wishFor,
  type Handover,
  type HandoverAsk,
} from "../../workspace/model/handover"
import { ago } from "../../model/when"
import { parseRemoteQualifiedId } from "../../workspace/model/gateway-id"
import { pageNames } from "../../workspace/model/sidebar-view"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import "./handoffs-page.css"

export default function HandoffsPage() {
  const dispatch = useWorkspaceDispatch()
  const { asks, chats } = useWorkspaceSelector(selectHandoverDesk)
  const { given, arriving } = handedAround(chats)
  const received = asks.items.length + arriving.length
  const [accepted, setAccepted] = useState<string | null>(null)
  useOpenOnceHere(accepted)
  useEffect(() => {
    void dispatch(lookForAsks())
  }, [dispatch])
  return (
    <div className="handoffs-page" data-handoffs>
      <h1 className="handoffs-title">{pageNames.handoffs}</h1>
      {asks.trouble === null ? null : (
        <QuietNote data-handoffs-trouble>{toldAs(asks.trouble, "")}</QuietNote>
      )}
      {received + given.length === 0 && accepted === null ? (
        <p className="handoffs-empty">Nothing is being handed over.</p>
      ) : null}
      <Group name="Received" count={received}>
        {asks.items.map((ask) => (
          <Ask key={ask.invitationId} ask={ask} onAccepted={setAccepted} />
        ))}
        {arriving.map((each) => (
          <Handed key={each.sessionId} handover={each} />
        ))}
      </Group>
      <Group name="Sent" count={given.length}>
        {given.map((each) => (
          <Handed key={each.sessionId} handover={each} />
        ))}
      </Group>
    </div>
  )
}

function Group({
  name,
  count,
  children,
}: {
  name: string
  count: number
  children: ReactNode
}) {
  if (count === 0) return null
  return (
    <section aria-label={name}>
      <h2 className="handoffs-head">{name}</h2>
      <ul role="list" className="handoffs-list">
        {children}
      </ul>
    </section>
  )
}

function Row({
  username,
  title,
  detail,
  note,
  onOpen,
  children,
  ...data
}: {
  username: string
  title: string
  detail: string
  note: string | null | undefined
  onOpen?: () => void
  children?: ReactNode
} & Record<`data-${string}`, string>) {
  const words = (
    <>
      <span className="handoffs-name">{title}</span>
      <span className="handoffs-detail">{detail}</span>
      {note ? (
        <span className="handoffs-detail" role="status">
          {note}
        </span>
      ) : null}
    </>
  )
  return (
    <li className="handoffs-row" {...data}>
      <RandomAvatar className="handoffs-person" seed={username} name={username} />
      {onOpen ? (
        <button type="button" className="handoffs-words" onClick={onOpen}>
          {words}
        </button>
      ) : (
        <div className="handoffs-words">{words}</div>
      )}
      <div className="handoffs-actions">{children}</div>
    </li>
  )
}

function useOpenChat() {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  return (sessionId: string) => {
    dispatch(openSession({ sessionId }))
    sidebar?.dispatch({ type: "workspaceMoved" })
  }
}

function useOpenOnceHere(sessionId: string | null) {
  const open = useOpenChat()
  const isHere = useWorkspaceSelector(
    (state) => sessionId !== null && selectIsOpenHere(state, sessionId),
  )
  const opens = useEffectEvent(() => {
    if (sessionId !== null) open(sessionId)
  })
  useEffect(() => {
    if (isHere) opens()
  }, [isHere])
}

function Ask({
  ask,
  onAccepted,
}: {
  ask: HandoverAsk
  onAccepted: (sessionId: string) => void
}) {
  const dispatch = useWorkspaceDispatch()
  const now = useNow(30_000)
  const { answers } = useWorkspaceSelector(selectHandoverDesk)
  const { invitationId, username, title, bytes, askedAtMs } = ask
  const answer = Object.hasOwn(answers, invitationId) ? answers[invitationId] : undefined
  const isWaiting = answer?.isWaiting === true
  const accept = async (projectId: string | null) => {
    const sessionId = await dispatch(acceptHandover({ invitationId, projectId }))
    if (sessionId !== null) onAccepted(sessionId)
  }
  return (
    <Row
      data-handover-ask={invitationId}
      username={username}
      title={title ?? "Untitled chat"}
      detail={`${username} · ${formatFileSize(bytes)} · ${ago(askedAtMs, now)}`}
      note={answer?.said && toldAs(answer.said, username)}
    >
      <Button
        variant="plain"
        size="28"
        disabled={isWaiting}
        onClick={() => void dispatch(declineHandover(invitationId))}
      >
        Decline
      </Button>
      <Accept isWaiting={isWaiting} onAccept={(projectId) => void accept(projectId)} />
    </Row>
  )
}

function Accept({
  isWaiting,
  onAccept,
}: {
  isWaiting: boolean
  onAccept: (projectId: string | null) => void
}) {
  const projects = useOwnProjects().filter(
    ({ id }) => parseRemoteQualifiedId(id) === null,
  )
  if (projects.length === 0)
    return (
      <Button
        variant="tinted"
        size="28"
        disabled={isWaiting}
        onClick={() => onAccept(null)}
      >
        Accept
      </Button>
    )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="tinted" size="28" disabled={isWaiting}>
          Accept
          <DesktopIcon name="chevronDown" size={12} />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="handoffs-projects">
        <MenuItem onSelect={() => onAccept(null)}>
          <DesktopIcon name="ownWords" />
          No project
        </MenuItem>
        <MenuSeparator />
        {projects.map(({ id, name }) => (
          <MenuItem key={id} onSelect={() => onAccept(id)}>
            <DesktopIcon name="folder" />
            {name}
          </MenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function Handed({ handover }: { handover: Handover }) {
  const dispatch = useWorkspaceDispatch()
  const open = useOpenChat()
  const { sessionId, side, stage, username } = handover
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const said = useWorkspaceSelector((state) => selectHandoverSaid(state, sessionId))
  const wish = wishFor(handover)
  return (
    <Row
      data-handed={stage}
      username={username}
      title={
        session?.title ?? (side === "given" ? "Untitled chat" : `Chat from ${username}`)
      }
      detail={standing(handover)}
      note={noteOn(handover, said)}
      onOpen={session ? () => open(sessionId) : undefined}
    >
      {wish ? (
        <Button
          variant="plain"
          size="28"
          onClick={() => dispatch(askOrEnd({ sessionId, wish }))}
        >
          {wish === "cancel" ? "Cancel" : "Take Back"}
        </Button>
      ) : null}
    </Row>
  )
}
