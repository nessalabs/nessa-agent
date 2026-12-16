/**
 * Settings › Teams (Advanced): the organization's teams as a tree, and one
 * team's page. Lists, people and every change are the gateway's: a change
 * names the revision last read, a refusal shows the gateway's reason and the
 * list is read again (TeamOwners.tla). The projects a team owns are the
 * index's, as the gateway listed them; moving one is `owner.transfer`.
 */
import { useCallback, useContext, useMemo, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  ModelKeysSection,
  MoveOwnerDialog,
  ProfilesSection,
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
  type KeyChange,
  type OwnedWork,
  type OwnerChoice,
  type PeopleList,
  type ProfileChange,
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
import { gatewayModels } from "../../workspace/application/workspace-state"
import { moveRefusal } from "../../workspace/ui/move-refusal"
import { groupRefusal, modelAccountRefusal, NessaRpcError } from "@nessa/client"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { CostLimitSection, useLimitEditor, type LimitScope } from "../../usage"
import { LimitsContext, TeamsContext } from "./teams-context"
import type { TeamsGateway } from "../adapters/teams-gateway"

const keyRefusalCode = (error: unknown): string | undefined =>
  modelAccountRefusal(error) ??
  (error instanceof NessaRpcError && error.code === "forbidden" ? "forbidden" : undefined)

/** What a just-made team is called until it is renamed. */
const newTeamName = "New team"

function dispatchJoinOrganization() {
  window.dispatchEvent(new CustomEvent("nessa:join-organization"))
}

export function TeamsTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const activeLabel = activeWorkspace?.activeLabel ?? "This Mac"
  if (activeWorkspace?.isLocal) {
    return (
      <div className="settings-local-workspace" data-local-workspace-teams="">
        <p>
          {activeLabel} is a local workspace with no one else to add. Join an organization
          to create shared teams and invite teammates.
        </p>
        <Button
          variant="inverse"
          size="30"
          data-join-organization=""
          onClick={dispatchJoinOrganization}
        >
          Join an organization
        </Button>
      </div>
    )
  }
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

type Invites = ReturnType<typeof useInvites>

function WithInvites({
  gateway,
  enabled,
  children,
}: {
  gateway: TeamsGateway
  enabled: boolean
  children: (invites: Invites) => ReactNode
}) {
  const read = useCallback((after?: string) => gateway.invited(after), [gateway])
  const send = useCallback((sent: InviteSent) => gateway.sendInvite(sent), [gateway])
  const now = Math.floor(useNow(60_000) / 1000)
  return children(useInvites({ read, send, now, enabled }))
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
  const [open, setOpen] = useState<{ id: string; made?: boolean } | undefined>()
  const [subTeamInvites, setSubTeamInvites] = useState(false)
  const [moving, setMoving] = useState<string | undefined>()
  const [createRefused, setCreateRefused] = useState<string | undefined>()
  const [learned, setLearned] = useState(0)
  const listed = list.kind === "read" ? list.value : undefined
  const tree = useMemo(() => (listed ? teamTree(listed.teams) : undefined), [listed])
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  const models = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, activeWorkspaceId),
  )
  const owned = useMemo(() => {
    const byTeam = new Map<string, OwnedWork[]>()
    for (const channel of channels) {
      if ((channel.gatewayId ?? LOCAL_GATEWAY_ID) !== activeWorkspaceId) continue
      if (channel.owner?.kind !== "group") continue
      const chats = Object.values(sessions).filter(
        (session) => session.channelId === channel.id,
      ).length
      const work = { id: channel.id, name: channel.name, chats, issues: 0 }
      byTeam.set(channel.owner.id, [...(byTeam.get(channel.owner.id) ?? []), work])
    }
    return byTeam
  }, [channels, sessions, activeWorkspaceId])
  const [people, rereadPeople] = useTeamRead(
    useCallback(
      () => (open ? gateway.people(open.id) : Promise.resolve([])),
      [gateway, open],
    ),
    open?.id ?? "",
  )
  const rootId = tree?.root.id
  const [everyone, rereadEveryone] = useTeamRead(
    useCallback(
      () => (open && rootId ? gateway.people(rootId) : Promise.resolve([])),
      [gateway, open, rootId],
    ),
    open && rootId ? rootId : "",
  )
  const [profiles, rereadProfiles] = useTeamRead(
    useCallback(
      () =>
        open ? gateway.profiles(open.id) : Promise.resolve({ revision: 0, profiles: [] }),
      [gateway, open],
    ),
    open?.id ?? "",
  )
  const [learnedProfiles, setLearnedProfiles] = useState(0)
  const profilesRevision = Math.max(
    profiles.kind === "read" ? profiles.value.revision : 0,
    learnedProfiles,
  )
  const changeProfile = useCallback(
    async (change: ProfileChange) => {
      if (!open) return
      try {
        const left =
          change.kind === "save"
            ? await gateway.saveProfile(profilesRevision, open.id, change.draft)
            : await gateway.removeProfile(profilesRevision, change.id)
        setLearnedProfiles((was) => Math.max(was, left))
      } finally {
        rereadProfiles()
      }
    },
    [gateway, open, profilesRevision, rereadProfiles],
  )
  const [modelKeys, rereadModelKeys] = useTeamRead(
    useCallback(
      () =>
        open
          ? gateway.modelKeys(open.id)
          : Promise.resolve({ revision: 0, keys: [], fallsBackToOrganization: false }),
      [gateway, open],
    ),
    open?.id ?? "",
  )
  const [learnedKeys, setLearnedKeys] = useState(0)
  const keysRevision = Math.max(
    modelKeys.kind === "read" ? modelKeys.value.revision : 0,
    learnedKeys,
  )
  const keysRead = modelKeys.kind === "read"
  const changeKey = useCallback(
    async (change: KeyChange) => {
      if (!open || !keysRead) throw new Error("Model keys were not read")
      try {
        const left = await gateway.changeKey(keysRevision, open.id, change)
        setLearnedKeys((was) => Math.max(was, left))
      } finally {
        rereadModelKeys()
      }
    },
    [gateway, open, keysRead, keysRevision, rereadModelKeys],
  )
  const atRoot = open !== undefined && open.id === rootId
  const limits = useContext(LimitsContext)
  const limitNameOf = useCallback(
    (scope: LimitScope): string => {
      if (scope.kind === "organization") return tree?.root.name ?? ""
      if (scope.kind === "team") return tree?.byId.get(scope.id)?.name ?? scope.id
      const listed = [people, everyone].flatMap((read) =>
        read.kind === "read" ? read.value : [],
      )
      return listed.find((each) => each.principalId === scope.id)?.name ?? scope.id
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
  const pageWith = (invites?: Invites) =>
    team && open ? (
      <TeamPage
        tree={tree}
        teamId={team.id}
        people={listedPeople(people)}
        everyone={everyone}
        owned={owned.get(team.id) ?? []}
        startRenaming={open.made}
        profiles={
          <ProfilesSection profiles={profiles} models={models} onChange={changeProfile} />
        }
        modelKeys={
          <ModelKeysSection
            keys={modelKeys}
            refusalCode={keyRefusalCode}
            onChange={changeKey}
          />
        }
        {...(invites && atRoot
          ? { inviteAction: invites.action, invites: invites.section }
          : {})}
        {...(!atRoot ? { onAddingPeople: () => setSubTeamInvites(true) } : {})}
        {...(invites && !atRoot && invites.status === "managed"
          ? {
              addPeopleInvite: {
                status: "managed" as const,
                onInvite: invites.openInvite,
              },
            }
          : invites && !atRoot && invites.status === "unmanaged" && invites.reason
            ? {
                addPeopleInvite: {
                  status: "unmanaged" as const,
                  reason: invites.reason,
                  ...(invites.reason === "local"
                    ? { onJoinOrganization: dispatchJoinOrganization }
                    : {}),
                },
              }
            : {})}
        {...(limitsShown
          ? {
              onPersonLimit: (person, anchor) =>
                limitEditor.open({ kind: "person", id: person.principalId }, anchor),
            }
          : {})}
        {...((limitsShown || limits.failure) && team.parentId !== null
          ? {
              costLimit: (
                <CostLimitSection
                  scope={{ kind: "team", id: team.id }}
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
          setSubTeamInvites(false)
          setOpen(id === undefined ? undefined : { id })
        }}
        onMoveWork={setMoving}
        onChange={async (change) => {
          let left: number | undefined
          try {
            left = await gateway.change(revision, team.id, change)
            if (change.kind === "delete") {
              setSubTeamInvites(false)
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
      {team && open ? (
        <WithInvites gateway={gateway} enabled={atRoot || subTeamInvites}>
          {(invites) => (
            <>
              {pageWith(invites)}
              {!atRoot ? invites.dialog : null}
            </>
          )}
        </WithInvites>
      ) : (
        <TeamsList
          tree={tree}
          ownedCounts={new Map([...owned].map(([id, work]) => [id, work.length]))}
          onOpen={(id) => {
            setSubTeamInvites(false)
            setOpen({ id })
          }}
          refusal={createRefused}
          onNewTeam={() => {
            setCreateRefused(undefined)
            void gateway.create(revision, tree.root.id, newTeamName).then(
              (made) => {
                setOpen({ id: made.id, made: true })
                changed(made.revision)
              },
              (error: unknown) => {
                setCreateRefused(
                  refusalText({ code: groupRefusal(error), change: "create" }),
                )
                changed()
              },
            )
          }}
        />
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
