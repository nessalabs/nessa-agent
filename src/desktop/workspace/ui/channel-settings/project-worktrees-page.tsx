import { useCallback, useMemo, useState } from "react"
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
import { Group, ItemRow, RowAction } from "../../../settings/ui/settings-controls"
import { useListsFrom } from "../../../settings/ui/use-environment-lists"
import { KeptRow, RemovedRow, useContents } from "../../../settings/ui/worktree-list-rows"
import { AgentTile } from "../chrome/agent-tile"
import { DesktopIcon } from "../../../ui/icons"
import { openSession } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { selectChannel, selectSession } from "../../adapters/store/selectors"
import { qualifyEntityId } from "../../model/gateway-id"

interface PageParts {
  readonly channelId: string
  readonly gatewayId: string
  readonly gateway: WorktreeSettingsGateway
  readonly onLeave: () => void
}

export function ProjectWorktreesPage(parts: PageParts) {
  const { gatewayId, gateway } = parts
  const read = useCallback(() => gateway.worktrees(), [gateway])
  const { stateOf, readAgain } = useListsFrom([gatewayId], read)
  const state = stateOf(gatewayId)
  const again = useCallback(() => readAgain(gatewayId), [readAgain, gatewayId])
  return (
    <div data-project-worktrees={parts.channelId}>
      {state.kind === "ready" ? (
        <ProjectWorktrees {...parts} everywhere={state.list} readAgain={again} />
      ) : (
        <Group>
          {state.kind === "unread" ? (
            <ItemRow
              label={<span role="status">Couldn’t read the worktrees.</span>}
              control={<RowAction onClick={() => void again()}>Try again</RowAction>}
            />
          ) : (
            <ItemRow label="Loading…" unavailable />
          )}
        </Group>
      )}
    </div>
  )
}

function ProjectWorktrees({
  channelId,
  gatewayId,
  gateway,
  onLeave,
  everywhere,
  readAgain,
}: PageParts & {
  readonly everywhere: Worktrees
  readonly readAgain: () => Promise<void>
}) {
  const store = useWorkspaceStore()
  const folder = useWorkspaceSelector((state) => selectChannel(state, channelId)?.folder)
  const list = useMemo(
    () =>
      ofProject(everywhere, {
        id: channelId,
        ...(folder === undefined ? {} : { folder }),
        projectOf: (chat) =>
          selectSession(store.getState(), qualifyEntityId(gatewayId, chat))?.channelId,
      }),
    [everywhere, channelId, folder, gatewayId, store],
  )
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
  if (list.all.length === 0)
    return (
      <Group note="A chat gets its own when you choose Own worktree before its first message.">
        <ItemRow
          label={list.areMore ? "There are more than fit here" : "None yet"}
          className="settings-row-quiet"
        />
      </Group>
    )
  return (
    <>
      {used.length > 0 ? (
        <Group title="In use" note={usedWords(used, contents)}>
          {used.map((worktree) => (
            <UsedRow
              key={worktree.sessionId}
              sessionId={qualifyEntityId(gatewayId, worktree.sessionId)}
              worktree={worktree}
              contents={contents.get(worktree.sessionId)}
              onLeave={onLeave}
            />
          ))}
        </Group>
      ) : null}
      {kept.length > 0 ? (
        <Group title="Kept">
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
        <Group title="Removed">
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
          <ItemRow label="There are more than fit here" className="settings-row-quiet" />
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
