import {
  createContext,
  Fragment,
  useContext,
  type ReactNode,
  type RefObject,
} from "react"
import { labelOf, useKeyBindings, type Binding } from "../../adapters/key-bindings"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../adapters/store/hooks"
import { focusPane, openAppView } from "../adapters/store/commands"
import {
  selectContentKind,
  selectFocusedSessionId,
  selectSession,
} from "../adapters/store/selectors"
import type { ChatCommand, ChatCommandGroup, PickedCommand } from "../model/chat-command"
import type { AppViewRef } from "../model/pane-item"
import { knownToSource } from "../model/revision"
import { offers } from "../model/viewer"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import { DesktopIcon } from "../../ui/icons"
import { AppFace } from "../../ui/app-face/app-face"
import { IconButton } from "../../ui/icon-button"
import {
  MenuGroup,
  MenuItem,
  MenuLabel,
  MenuSeparator,
  MenuShortcut,
} from "../../ui/menu"
import { useSidebarView } from "./chrome/sidebar-view"
import { sharedHere } from "./share-people"
import { keysReach } from "./keys-in-front"

export interface ChatCommands {
  readonly groups: readonly ChatCommandGroup[]
  readonly pick: (page: AppViewRef, picked: PickedCommand) => void
}

const Commands = createContext<ChatCommands | null>(null)

export function ChatCommandsProvider({
  commands,
  children,
}: {
  commands: ChatCommands
  children: ReactNode
}) {
  return <Commands.Provider value={commands}>{children}</Commands.Provider>
}

const noGroups: readonly ChatCommandGroup[] = []

type WorkspaceState = Parameters<Parameters<typeof useWorkspaceSelector>[0]>[0]

function commandedChat(state: WorkspaceState, sessionId: string): string | undefined {
  const session = selectSession(state, sessionId)
  return session !== undefined &&
    knownToSource(session) &&
    offers("conversation", session.access ?? "owner").own
    ? sharedHere(sessionId)
    : undefined
}

function useRunChatCommand() {
  const commands = useContext(Commands)
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  return (
    { id, view, opens }: ChatCommand,
    { sessionId, pane }: { sessionId: string; pane?: PaneKey },
  ): boolean => {
    const conversationId = commandedChat(store.getState(), sessionId)
    if (!commands || conversationId === undefined) return false
    if (pane !== undefined) dispatch(focusPane({ pane }))
    commands.pick(view, { id, reference: { kind: "session", sessionId: conversationId } })
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(openAppView({ app: view, beside: opens === "beside" }))
    return true
  }
}

function useCommandGroups(sessionId: string): readonly ChatCommandGroup[] {
  const commands = useContext(Commands)
  const offered = useWorkspaceSelector(
    (state) => commandedChat(state, sessionId) !== undefined,
  )
  return commands && offered ? commands.groups : noGroups
}

const iconOf = ({ opens }: ChatCommand) => (opens === "beside" ? "openBeside" : "open")

const bindingsOf = (
  { shortcut }: ChatCommand,
  command: string,
): readonly Binding<string>[] =>
  shortcut === undefined || shortcut.heldBy !== undefined
    ? []
    : [{ chord: shortcut.chord, command }]

const shortcutLabel = (command: ChatCommand) =>
  labelOf(bindingsOf(command, command.id), command.id)

export function useChatCommandKeys(
  header: RefObject<HTMLElement | null>,
  { sessionId, pane }: { sessionId: string; pane: PaneKey },
): void {
  const run = useRunChatCommand()
  const store = useWorkspaceStore()
  const commands = useCommandGroups(sessionId).flatMap((group) => group.commands)
  const bindings = commands.flatMap((command, index) =>
    bindingsOf(command, String(index)),
  )
  useKeyBindings(bindings, (index) => {
    const state = store.getState()
    const command = commands[Number(index)]
    if (
      command === undefined ||
      selectFocusedSessionId(state) !== sessionId ||
      !keysReach(header.current, state) ||
      selectContentKind(state) !== "panes"
    )
      return false
    return run(command, { sessionId, pane })
  })
}

export function ChatCommandButtons({
  sessionId,
  pane,
}: {
  sessionId: string
  pane: PaneKey
}) {
  const run = useRunChatCommand()
  return useCommandGroups(sessionId).flatMap((group) =>
    group.commands
      .filter((command) => command.button)
      .map((command) => (
        <IconButton
          key={`${group.appId}:${command.id}`}
          icon={
            <AppFace
              face={{ kind: "app", appId: group.appId, name: command.title }}
              size={16}
            />
          }
          label={command.title}
          shortcut={shortcutLabel(command)}
          draggable={false}
          data-chat-command-button={`${group.appId}:${command.id}`}
          onClick={(event) => {
            event.stopPropagation()
            run(command, { sessionId, pane })
          }}
        />
      )),
  )
}

export function ChatCommandItems({
  sessionId,
  pane,
}: {
  sessionId: string
  pane?: PaneKey
}) {
  const run = useRunChatCommand()
  return useCommandGroups(sessionId).map((group) => (
    <Fragment key={group.appId}>
      <MenuSeparator />
      <MenuGroup data-chat-commands={group.appId}>
        <MenuLabel>{group.appName}</MenuLabel>
        {group.commands.map((command) => {
          const shortcut = shortcutLabel(command)
          return (
            <MenuItem key={command.id} onSelect={() => run(command, { sessionId, pane })}>
              <DesktopIcon name={iconOf(command)} />
              {command.title}
              {shortcut ? <MenuShortcut>{shortcut}</MenuShortcut> : null}
            </MenuItem>
          )
        })}
      </MenuGroup>
    </Fragment>
  ))
}
