import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { formatFileSize } from "@nessa-ui/react/file-preview"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { useNow } from "../../../clock"
import { useOwnProjects } from "../../issues/ui/own-projects"
import { IconButton } from "../../ui/icon-button"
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
  selectHandover,
  selectHandoverDesk,
  selectHandoverSaid,
  selectIsOpenHere,
  selectSession,
} from "../../workspace/adapters/store/selectors"
import {
  noteOn,
  standing,
  toldAs,
  wishFor,
  type Handover,
  type HandoverAsk,
} from "../../workspace/model/handover"
import { ago } from "../../model/when"
import {
  isDefaultChannel,
  parseRemoteQualifiedId,
} from "../../workspace/model/gateway-id"
import { pageNames } from "../../workspace/model/sidebar-view"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { useHandoffs } from "../../workspace/ui/handover/use-handoffs"
import "./handoffs-page.css"

export default function HandoffsPage({ channel }: { channel?: string }) {
  const dispatch = useWorkspaceDispatch()
  const { asks: asked } = useWorkspaceSelector(selectHandoverDesk)
  const { trouble } = asked
  const { asks, arriving, given } = useHandoffs(channel)
  const [accepted, setAccepted] = useState<Readonly<Record<string, string | null>>>({})
  const opening = Object.keys(accepted)
  const [isOver, setOver] = useState(false)
  const title = useRef<HTMLHeadingElement>(null)
  const count = asks.length + arriving.length + given.length
  useEffect(() => {
    void dispatch(lookForAsks())
  }, [dispatch])
  useLayoutEffect(() => {
    if (document.activeElement === document.body) title.current?.focus()
  }, [count])
  const settled = (sessionId: string, came: boolean) => {
    setAccepted(({ [sessionId]: _, ...others }) => others)
    if (!came) setOver(true)
  }
  return (
    <div className="handoffs-page" data-handoffs>
      <div className="handoffs-in">
        <h1 ref={title} className="handoffs-title" tabIndex={-1} data-handoffs-title>
          {pageNames.handoffs}
        </h1>
        {trouble === null ? null : (
          <QuietNote data-handoffs-trouble>{toldAs(trouble, "")}</QuietNote>
        )}
        {isOver ? (
          <QuietNote>That chat was taken back before it arrived.</QuietNote>
        ) : null}
        {count === 0 && opening.length === 0 && !isOver && trouble === null ? (
          <p className="handoffs-empty">Nothing is being handed over.</p>
        ) : null}
        {opening.map((each) => (
          <OpensOnceHere key={each} sessionId={each} onSettled={settled} />
        ))}
        <Group name="Received" count={asks.length + arriving.length}>
          {asks.map((ask) => (
            <Ask
              key={ask.invitationId}
              ask={ask}
              channel={channel}
              onAccepted={(sessionId) => {
                setOver(false)
                setAccepted((held) => ({ ...held, [sessionId]: ask.title }))
              }}
            />
          ))}
          {arriving.map((each) => (
            <Handed
              key={each.sessionId}
              handover={each}
              title={
                Object.hasOwn(accepted, each.sessionId) ? accepted[each.sessionId] : null
              }
            />
          ))}
        </Group>
        <Group name="Sent" count={given.length}>
          {given.map((each) => (
            <Handed key={each.sessionId} handover={each} />
          ))}
        </Group>
      </div>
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
    </>
  )
  return (
    <li className="handoffs-row" {...data}>
      <RandomAvatar className="handoffs-person" seed={username} name={username} />
      <div className="handoffs-said">
        {onOpen ? (
          <button type="button" className="handoffs-words" onClick={onOpen}>
            {words}
          </button>
        ) : (
          <div className="handoffs-words">{words}</div>
        )}
        {note ? (
          <p className="handoffs-detail" role="status">
            {note}
          </p>
        ) : null}
      </div>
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

function OpensOnceHere({
  sessionId,
  onSettled,
}: {
  sessionId: string
  onSettled: (sessionId: string, came: boolean) => void
}) {
  const open = useOpenChat()
  const isHere = useWorkspaceSelector((state) => selectIsOpenHere(state, sessionId))
  const isHeld = useWorkspaceSelector(
    (state) => selectHandover(state, sessionId) !== undefined,
  )
  const settles = useEffectEvent(() => {
    if (isHere) {
      onSettled(sessionId, true)
      open(sessionId)
    } else if (!isHeld) onSettled(sessionId, false)
  })
  useEffect(() => settles(), [isHere, isHeld])
  return null
}

function Ask({
  ask,
  channel,
  onAccepted,
}: {
  ask: HandoverAsk
  channel: string | undefined
  onAccepted: (sessionId: string) => void
}) {
  const dispatch = useWorkspaceDispatch()
  const now = useNow(30_000)
  const { answers } = useWorkspaceSelector(selectHandoverDesk)
  const { invitationId, username, title, bytes, askedAtMs } = ask
  const answer = Object.hasOwn(answers, invitationId) ? answers[invitationId] : undefined
  const isWaiting = answer?.isWaiting === true
  const decline = () => {
    if (!isWaiting) void dispatch(declineHandover(invitationId))
  }
  const accept = async (projectId: string | null) => {
    if (isWaiting) return
    const sessionId = await dispatch(acceptHandover({ invitationId, projectId }))
    if (sessionId !== null) onAccepted(sessionId)
  }
  return (
    <Row
      data-handover-ask={invitationId}
      username={username}
      title={title ?? "New chat"}
      detail={`${username} · ${formatFileSize(bytes)} · ${ago(askedAtMs, now)}`}
      note={answer?.said && toldAs(answer.said, username)}
    >
      <Accept
        channel={channel}
        isWaiting={isWaiting}
        onAccept={(projectId) => void accept(projectId)}
      />
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <IconButton
            className="handoffs-more"
            icon="moreHorizontal"
            label="More"
            size="sm"
            aria-disabled={isWaiting}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <MenuItem onSelect={decline}>
            <DesktopIcon name="close" />
            Decline
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </Row>
  )
}

function Accept({
  channel,
  isWaiting,
  onAccept,
}: {
  channel: string | undefined
  isWaiting: boolean
  onAccept: (projectId: string | null) => void
}) {
  const projects = useOwnProjects().filter(
    ({ id }) => parseRemoteQualifiedId(id) === null,
  )
  const here = projects.find(({ id }) => id === channel)?.id ?? null
  const isPlaced = here !== null || (channel !== undefined && isDefaultChannel(channel))
  if (isPlaced || projects.length === 0)
    return (
      <Button
        variant="tinted"
        size="28"
        aria-disabled={isWaiting}
        onClick={() => onAccept(here)}
      >
        Accept
      </Button>
    )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="tinted" size="28" aria-disabled={isWaiting}>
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

function Handed({
  handover,
  title = null,
}: {
  handover: Handover
  title?: string | null
}) {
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
        session?.title.trim() ||
        title ||
        (side === "given" ? "New chat" : `Chat from ${username}`)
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
