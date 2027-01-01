import { useCallback, useMemo, useState } from "react"
import { shallowEqual } from "react-redux"
import type { WorktreeSettingsGateway } from "../../../settings/adapters/worktree-settings-gateway"
import {
  grouped,
  ofProject,
  usedRowWords,
  usedWords,
  type Worktree,
  type WorktreeContents,
  type Worktrees,
} from "../../../settings/model/worktree-list"
import { setting } from "../../../settings/model/settings-catalogue"
import type { WorktreesOf } from "../../../settings/ui/environments-provider"
import { Group, ItemRow, RowAction } from "../../../settings/ui/settings-controls"
import { useListsFrom } from "../../../settings/ui/use-environment-lists"
import { KeptRow, RemovedRow, useContents } from "../../../settings/ui/worktree-list-rows"
import { AgentTile } from "../chrome/agent-tile"
import { DesktopIcon } from "../../../ui/icons"
import { openSession } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChannel,
  selectChatNamed,
  selectGatewaysById,
  selectSession,
} from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID, qualifyEntityId, readsFrom } from "../../model/gateway-id"
import { partsOf, type ProjectPart } from "../../model/project-join"

export interface WorktreeComputer extends ProjectPart {
  readonly name: string
  readonly isOnline: boolean
}

export function useWorktreeComputers(channelId: string): readonly WorktreeComputer[] {
  const project = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const gateways = useWorkspaceSelector(selectGatewaysById)
  return useMemo(() => {
    if (!project) return []
    return partsOf(project).flatMap((part) => {
      const gateway = Object.hasOwn(gateways, part.gatewayId)
        ? gateways[part.gatewayId]
        : undefined
      if (gateway?.isOrganization) return []
      const isLocal = part.gatewayId === LOCAL_GATEWAY_ID
      return {
        ...part,
        name: gateway?.label ?? (isLocal ? "This Mac" : "Another computer"),
        isOnline: isLocal || (gateway !== undefined && readsFrom(gateway)),
      }
    })
  }, [project, gateways])
}

const itsOwn = (
  state: Parameters<typeof selectSession>[0],
  channelId: string,
  { gatewayId, folder }: ProjectPart,
  everywhere: Worktrees,
) => {
  const chatNamed = selectChatNamed(state)
  return ofProject(everywhere, {
    id: channelId,
    ...(folder === undefined ? {} : { folder }),
    projectOf: (chat) =>
      selectSession(state, chatNamed(qualifyEntityId(gatewayId, chat)))?.channelId,
  }).all
}

export function ProjectWorktreesPage({
  channelId,
  computers,
  worktreesOf,
  onLeave,
}: {
  readonly channelId: string
  readonly computers: readonly WorktreeComputer[]
  readonly worktreesOf: WorktreesOf
  readonly onLeave: () => void
}) {
  const read = useCallback((id: string) => worktreesOf(id).worktrees(), [worktreesOf])
  const { stateOf, readAgain } = useListsFrom(
    computers.filter(({ isOnline }) => isOnline).map(({ gatewayId }) => gatewayId),
    read,
  )
  const areSeveral = computers.length > 1
  const areNone = useWorkspaceSelector((state) =>
    computers.every((computer) => {
      const held = stateOf(computer.gatewayId)
      return (
        computer.isOnline &&
        held.kind === "ready" &&
        !held.list.areMore &&
        itsOwn(state, channelId, computer, held.list).length === 0
      )
    }),
  )
  return (
    <div data-project-worktrees={channelId}>
      {areNone ? (
        <Group note="A chat in a Git repository gets its own when you choose Own worktree before its first message.">
          <ItemRow label="None yet" className="settings-row-quiet" />
        </Group>
      ) : (
        computers.map((computer) => {
          const { gatewayId, name, isOnline } = computer
          const held = stateOf(gatewayId)
          const again = () => readAgain(gatewayId)
          if (isOnline && held.kind === "ready")
            return (
              <WorktreesOn
                key={gatewayId}
                channelId={channelId}
                computer={computer}
                place={areSeveral ? name : undefined}
                gateway={worktreesOf(gatewayId)}
                everywhere={held.list}
                readAgain={again}
                onLeave={onLeave}
              />
            )
          return (
            <Group key={gatewayId}>
              {!isOnline ? (
                <ItemRow label={name} detail="Offline." unavailable />
              ) : held.kind === "unread" ? (
                <ItemRow
                  label={
                    <span role="status">
                      {areSeveral
                        ? `Couldn’t read the worktrees on ${name}.`
                        : "Couldn’t read the worktrees."}
                    </span>
                  }
                  control={<RowAction onClick={() => void again()}>Try again</RowAction>}
                />
              ) : (
                <ItemRow label={areSeveral ? name : "Loading…"} unavailable />
              )}
            </Group>
          )
        })
      )}
    </div>
  )
}

function WorktreesOn({
  channelId,
  computer,
  place,
  gateway,
  everywhere,
  readAgain,
  onLeave,
}: {
  readonly channelId: string
  readonly computer: WorktreeComputer
  readonly place: string | undefined
  readonly gateway: WorktreeSettingsGateway
  readonly everywhere: Worktrees
  readonly readAgain: () => Promise<void>
  readonly onLeave: () => void
}) {
  const { gatewayId } = computer
  const chatNamed = useWorkspaceSelector(selectChatNamed)
  const all = useWorkspaceSelector(
    (state) => itsOwn(state, channelId, computer, everywhere),
    shallowEqual,
  )
  const list = useMemo(() => ({ ...everywhere, all }), [everywhere, all])
  const titled = (title: string) => (place ? `${title} on ${place}` : title)
  const contents = useContents(gateway, list)
  const [areAllShown, setAllShown] = useState(false)
  const [movedChat, setMovedChat] = useState<string>()
  const { used, kept, removed, areMoreRemoved } = useMemo(
    () => grouped(list, areAllShown),
    [list, areAllShown],
  )
  const source = { gateway, readAgain }
  const row = (worktree: Worktree) => ({
    source,
    list,
    worktree,
    name: worktree.branch,
    isMoved: movedChat === worktree.sessionId,
    onMove: () => setMovedChat(worktree.sessionId),
  })
  return (
    <>
      {used.length > 0 ? (
        <Group title={titled("In use")} note={usedWords(used, contents)}>
          {used.map((worktree) => (
            <UsedRow
              key={worktree.sessionId}
              sessionId={chatNamed(qualifyEntityId(gatewayId, worktree.sessionId))}
              worktree={worktree}
              contents={contents.get(worktree.sessionId)}
              onLeave={onLeave}
            />
          ))}
        </Group>
      ) : null}
      {kept.length > 0 ? (
        <Group title={titled("Kept")} note={setting("worktree-list").detail}>
          {kept.map((worktree) => (
            <KeptRow
              key={worktree.sessionId}
              {...row(worktree)}
              contents={contents.get(worktree.sessionId)}
            />
          ))}
        </Group>
      ) : null}
      {removed.length > 0 ? (
        <Group title={titled("Removed")}>
          {removed.map((worktree) => (
            <RemovedRow key={worktree.sessionId} {...row(worktree)} />
          ))}
          {areMoreRemoved ? (
            <ItemRow
              label="Older removed ones"
              control={<RowAction onClick={() => setAllShown(true)}>Show all</RowAction>}
            />
          ) : null}
        </Group>
      ) : null}
      {list.areMore ? (
        <Group>
          <ItemRow
            label={
              place
                ? `There may be more on ${place} than fit here`
                : "There may be more than fit here"
            }
            className="settings-row-quiet"
          />
        </Group>
      ) : null}
    </>
  )
}

function UsedRow({
  sessionId,
  worktree,
  contents,
  onLeave,
}: {
  readonly sessionId: string
  readonly worktree: Worktree
  readonly contents: WorktreeContents | "unread" | undefined
  readonly onLeave: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId))
  if (!chat)
    return (
      <ItemRow
        label={worktree.branch}
        detail={usedRowWords(undefined, contents) || undefined}
        data-worktree-used={worktree.sessionId}
      />
    )
  return (
    <ItemRow
      className="project-worktree"
      leading={<AgentTile model={chat.model} size={22} />}
      label={
        <button
          type="button"
          className="project-worktree-open"
          onClick={() => {
            dispatch(openSession({ sessionId }))
            onLeave()
          }}
        >
          {chat.title}
        </button>
      }
      detail={usedRowWords(worktree.branch, contents)}
      data-worktree-used={worktree.sessionId}
      control={
        <span className="project-worktree-go" aria-hidden="true">
          <DesktopIcon name="chevronRight" size={16} />
        </span>
      }
    />
  )
}
