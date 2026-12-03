/**
 * Settings › Teams (Advanced): the organization's teams as a tree, and one
 * team's page. Lists, people and every change are the gateway's: a change
 * names the revision last read, a refusal shows the gateway's reason and the
 * list is read again (TeamOwners.tla). The projects a team owns are the
 * index's, as the gateway listed them; moving one is `owner.transfer`.
 */
import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react"
import {
  MoveOwnerDialog,
  TeamPage,
  TeamsList,
  listRefusalText,
  sameOwner,
  teamTree,
  useTeamRead,
  type OwnedWork,
  type OwnerChoice,
} from "../../teams"
import {
  readOwnerChoices,
  transferChannelOwner,
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { DesktopIcon } from "../../ui/icons"
import type { TeamsGateway } from "../adapters/teams-gateway"

const TeamsContext = createContext<TeamsGateway | undefined>(undefined)

export function TeamsProvider({
  gateway,
  children,
}: {
  gateway: TeamsGateway | undefined
  children: ReactNode
}) {
  return <TeamsContext.Provider value={gateway}>{children}</TeamsContext.Provider>
}

/** What a just-made team is called until it is renamed. */
const newTeamName = "New team"

export function TeamsTab() {
  const gateway = useContext(TeamsContext)
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect to a gateway to see its teams.</p>
      </div>
    )
  return <Teams gateway={gateway} />
}

function Teams({ gateway }: { gateway: TeamsGateway }) {
  const [list, reread] = useTeamRead(
    useCallback(() => gateway.list(), [gateway]),
    "teams",
  )
  const [open, setOpen] = useState<{ id: string; made?: boolean } | undefined>()
  const [moving, setMoving] = useState<string | undefined>()
  const tree = useMemo(
    () => (list.value ? teamTree(list.value.teams) : undefined),
    [list.value],
  )
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  const owned = useMemo(() => {
    const byTeam = new Map<string, OwnedWork[]>()
    for (const channel of channels) {
      if ((channel.gatewayId ?? LOCAL_GATEWAY_ID) !== LOCAL_GATEWAY_ID) continue
      if (channel.owner?.kind !== "group") continue
      const chats = Object.values(sessions).filter(
        (session) => session.channelId === channel.id,
      ).length
      const work = { id: channel.id, name: channel.name, chats, issues: 0 }
      byTeam.set(channel.owner.id, [...(byTeam.get(channel.owner.id) ?? []), work])
    }
    return byTeam
  }, [channels, sessions])
  const [people] = useTeamRead(
    useCallback(
      () => (open ? gateway.people(open.id) : Promise.resolve([])),
      [gateway, open],
    ),
    open?.id ?? "",
  )

  if (!list.value || !tree)
    return (
      <p className="settings-empty-line" role="status">
        {list.failed ? listRefusalText(list.failed) : null}
      </p>
    )
  const revision = list.value.revision
  const team = open ? tree.byId.get(open.id) : undefined
  const movingWork = moving
    ? channels.find((channel) => channel.id === moving)
    : undefined
  return (
    <div className="settings-teams" data-settings-teams="">
      {team && open ? (
        <TeamPage
          tree={tree}
          teamId={team.id}
          people={people.value ?? []}
          owned={owned.get(team.id) ?? []}
          startRenaming={open.made}
          onOpenTeam={(id) => setOpen(id === undefined ? undefined : { id })}
          onMoveWork={setMoving}
          onChange={async (change) => {
            try {
              await gateway.change(revision, team.id, change)
              if (change.kind === "delete") setOpen(undefined)
            } finally {
              reread()
            }
          }}
        />
      ) : (
        <TeamsList
          tree={tree}
          ownedCounts={new Map([...owned].map(([id, work]) => [id, work.length]))}
          onOpen={(id) => setOpen({ id })}
          onNewTeam={() => {
            void gateway.create(revision, tree.root.id, newTeamName).then(
              (id) => {
                setOpen({ id, made: true })
                reread()
              },
              () => reread(),
            )
          }}
        />
      )}
      {movingWork ? (
        <MoveWork
          channelId={movingWork.id}
          name={movingWork.name}
          onDone={() => {
            setMoving(undefined)
            reread()
          }}
        />
      ) : null}
    </div>
  )
}

/** Moving a team's project to another owner, from the delete dialog's Move…. */
function MoveWork({
  channelId,
  name,
  onDone,
}: {
  channelId: string
  name: string
  onDone: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const owner = useWorkspaceSelector(
    (state) =>
      state.workspace.channels.find((channel) => channel.id === channelId)?.owner,
  )
  const [sending, setSending] = useState(false)
  const [choices] = useTeamRead(
    useCallback(
      () => dispatch(readOwnerChoices({ gatewayId: LOCAL_GATEWAY_ID })),
      [dispatch],
    ),
    channelId,
  )
  if (!choices.value || !owner) return null
  const shown: OwnerChoice[] = choices.value.map((each) => ({
    owner: each.owner,
    name: each.name ?? "Just you",
    ...(each.name === null ? {} : { people: each.people }),
    current: sameOwner(each.owner, owner),
  }))
  return (
    <MoveOwnerDialog
      workName={name}
      choices={shown}
      sending={sending}
      onCancel={onDone}
      onMove={(to) => {
        setSending(true)
        void dispatch(transferChannelOwner({ channelId, to })).finally(onDone)
      }}
    />
  )
}
