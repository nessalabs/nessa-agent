import { useCallback, useContext, useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  MoveOwnerDialog,
  ReadFailure,
  TeamPage,
  TeamsList,
  listRefusalText,
  refusalText,
  sameOwner,
  teamTree,
  useInvites,
  useTeamRead,
  type InviteSent,
  type OwnerChoice,
  type PeopleList,
  type Shown,
  type TeamPerson,
} from "../../teams"
import {
  LOCAL_GATEWAY_ID,
  readOwnerChoices,
  transferChannelOwner,
  useActiveWorkspace,
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace"
import { moveRefusal } from "../../workspace/ui/move-refusal"
import { groupRefusal } from "@nessa/client/internal"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { CostLimitSection, useLimitEditor, type LimitScope } from "../../usage"
import { SettingsHeaderAction } from "./settings-controls"
import { LimitsContext, TeamsContext } from "./teams-context"
import { useOwnedWork } from "./use-owned-work"
import { useTeamAccounts } from "./use-team-accounts"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { scopeName } from "../model/scope-name"

/** What a just-made team is called until it is renamed. */
const newTeamName = "New team"

export function TeamsTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view teams.</p>
      </div>
    )
  return (
    <Teams
      key={activeWorkspaceId}
      gateway={gateway}
      activeWorkspaceId={activeWorkspaceId}
    />
  )
}

function Teams({
  gateway,
  activeWorkspaceId,
}: {
  gateway: TeamsGateway
  activeWorkspaceId: string
}) {
  const [list, reread] = useTeamRead(
    useCallback(() => gateway.list(), [gateway]),
    `teams:${activeWorkspaceId}`,
  )
  const hasInvites = typeof gateway.invited === "function"
  const readInvites = useCallback(
    (after?: string) =>
      typeof gateway.invited === "function"
        ? gateway.invited(after)
        : Promise.resolve({ managed: false as const }),
    [gateway],
  )
  const sendInvite = useCallback(
    (sent: InviteSent) => gateway.sendInvite(sent),
    [gateway],
  )
  const now = Math.floor(useNow(60_000) / 1000)
  const invites = useInvites({
    read: readInvites,
    send: sendInvite,
    now,
    enabled: hasInvites,
  })
  const [open, setOpen] = useState<{ id: string; made?: boolean } | undefined>()
  const [moving, setMoving] = useState<string | undefined>()
  const [createRefused, setCreateRefused] = useState<string | undefined>()
  const [learned, setLearned] = useState(0)
  const listed = list.kind === "read" ? list.value : undefined
  const tree = useMemo(() => (listed ? teamTree(listed.teams) : undefined), [listed])
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const owned = useOwnedWork(activeWorkspaceId)
  const [people, rereadPeople] = useTeamRead(
    useCallback(
      () => (open ? gateway.people(open.id) : Promise.resolve([])),
      [gateway, open],
    ),
    open?.id ?? "",
  )
  const rootId = tree?.root.groupId
  const [everyone, rereadEveryone] = useTeamRead(
    useCallback(
      () => (open && rootId ? gateway.people(rootId) : Promise.resolve([])),
      [gateway, open, rootId],
    ),
    open && rootId ? rootId : "",
  )
  const accounts = useTeamAccounts(gateway, activeWorkspaceId, open?.id)
  const limits = useContext(LimitsContext)
  const limitNameOf = useCallback(
    (scope: LimitScope): string => {
      const here =
        scope.kind === "person" && people.kind === "read"
          ? people.value.find((each) => each.principalId === scope.id)
          : undefined
      return (
        here?.name ??
        scopeName(scope, {
          tree,
          people: everyone.kind === "read" ? everyone.value : undefined,
        })
      )
    },
    [tree, people, everyone],
  )
  const limitEditor = useLimitEditor({
    limits: limits.limits,
    nameOf: limitNameOf,
    onChange: limits.change,
  })
  const limitsShown = limits.known
  const changed = (revision?: number) => {
    if (revision !== undefined) setLearned((was) => Math.max(was, revision))
    reread()
    rereadPeople()
    rereadEveryone()
  }

  if (list.kind === "failed")
    return <ReadFailure text={listRefusalText(list.error)} retry={list.retry} />
  if (!listed || !tree) return <p className="settings-empty-line" role="status" />
  const revision = Math.max(listed.revision, learned)
  const team = open ? tree.byId.get(open.id) : undefined
  const movingWork = moving
    ? channels.find((channel) => channel.id === moving)
    : undefined
  const createTeam = () => {
    setCreateRefused(undefined)
    void gateway.create(revision, tree.root.groupId, newTeamName).then(
      (made) => {
        setOpen({ id: made.id, made: true })
        changed(made.revision)
      },
      (error: unknown) => {
        setCreateRefused(refusalText({ code: groupRefusal(error), change: "create" }))
        changed()
      },
    )
  }
  const page =
    team && open ? (
      <TeamPage
        tree={tree}
        teamId={team.groupId}
        people={listedPeople(people)}
        everyone={everyone}
        owned={owned.get(team.groupId) ?? []}
        startRenaming={open.made}
        {...accounts}
        {...(invites.status === "managed"
          ? {
              addPeopleInvite: {
                status: "managed" as const,
                onInvite: invites.openInvite,
              },
            }
          : invites.status === "unmanaged" && invites.reason
            ? {
                addPeopleInvite: {
                  status: "unmanaged" as const,
                  reason: invites.reason,
                },
              }
            : {})}
        {...(limitsShown
          ? {
              onPersonLimit: (person, anchor) =>
                limitEditor.open({ kind: "person", id: person.principalId }, anchor),
            }
          : {})}
        {...(limitsShown || limits.failure
          ? {
              costLimit: (
                <CostLimitSection
                  scope={{ kind: "team", id: team.groupId }}
                  name={team.name}
                  limits={limits.limits}
                  busy={limitEditor.sending}
                  failure={limits.failure}
                  onLimit={limitEditor.open}
                />
              ),
            }
          : {})}
        onOpenTeam={(id) => {
          setOpen(id === undefined ? undefined : { id })
        }}
        onMoveWork={setMoving}
        onChange={async (change) => {
          let left: number | undefined
          try {
            left = await gateway.change(revision, team.groupId, change)
            if (change.kind === "delete") {
              setOpen(undefined)
            }
          } finally {
            changed(left)
          }
        }}
      />
    ) : null
  return (
    <div className="settings-teams" data-settings-teams="">
      {page ? (
        <>
          {page}
          {invites.dialog}
        </>
      ) : (
        <>
          <SettingsHeaderAction>
            <Button variant="inverse" size="30" onClick={createTeam}>
              New team…
            </Button>
          </SettingsHeaderAction>
          <TeamsList
            tree={tree}
            ownedCounts={new Map([...owned].map(([id, work]) => [id, work.length]))}
            onOpen={(id) => {
              setOpen({ id })
            }}
            refusal={createRefused}
          />
        </>
      )}
      {limitEditor.element}
      {movingWork ? (
        <MoveWork
          channelId={movingWork.id}
          name={movingWork.name}
          gatewayId={activeWorkspaceId}
          onDone={() => {
            setMoving(undefined)
            changed()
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
  gatewayId,
  onDone,
}: {
  channelId: string
  name: string
  gatewayId: string
  onDone: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const owner = useWorkspaceSelector(
    (state) =>
      state.workspace.channels.find((channel) => channel.id === channelId)?.owner,
  )
  const [choices] = useTeamRead(
    useCallback(() => dispatch(readOwnerChoices({ gatewayId })), [dispatch, gatewayId]),
    `${gatewayId}:${channelId}`,
  )
  if (!owner) return null
  const shown: Shown<readonly OwnerChoice[]> =
    choices.kind === "read"
      ? {
          kind: "read",
          value: choices.value.map((each) => ({
            owner: each.owner,
            name: each.name ?? "Just you",
            ...(each.name === null ? {} : { people: each.people }),
            current: sameOwner(each.owner, owner),
          })),
        }
      : choices
  return (
    <MoveOwnerDialog
      workName={name}
      choices={shown}
      refusal={moveRefusal}
      onCancel={onDone}
      onMoved={onDone}
      onMove={(to) => dispatch(transferChannelOwner({ channelId, to }))}
    />
  )
}

function listedPeople(read: Shown<readonly TeamPerson[]>): Shown<PeopleList> {
  return read.kind === "read"
    ? { kind: "read", value: { people: read.value, complete: true } }
    : read
}
