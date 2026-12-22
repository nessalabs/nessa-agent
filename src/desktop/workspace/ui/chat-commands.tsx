import { createContext, Fragment, useContext, type ReactNode } from "react"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../adapters/store/hooks"
import { focusPane, openAppView } from "../adapters/store/commands"
import { selectSession } from "../adapters/store/selectors"
import type { ChatCommandGroup, PickedCommand } from "../model/chat-command"
import type { AppViewRef } from "../model/pane-item"
import { knownToSource } from "../model/revision"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import { DesktopIcon } from "../../ui/icons"
import { MenuGroup, MenuItem, MenuLabel, MenuSeparator } from "../../ui/menu"
import { useSidebarView } from "./chrome/sidebar-view"
import { sharedHere } from "./share-people"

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

export function ChatCommandItems({
  sessionId,
  pane,
}: {
  sessionId: string
  pane?: PaneKey
}) {
  const commands = useContext(Commands)
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const begun = useWorkspaceSelector((state) => {
    const session = selectSession(state, sessionId)
    return session !== undefined && knownToSource(session)
  })
  const conversationId = sharedHere(sessionId)
  if (!commands || !begun || conversationId === undefined) return null
  return commands.groups.map((group) => (
    <Fragment key={group.appId}>
      <MenuSeparator />
      <MenuGroup data-chat-commands={group.appId}>
        <MenuLabel>{group.appName}</MenuLabel>
        {group.commands.map(({ id, title, view, opens }) => (
          <MenuItem
            key={id}
            onSelect={() => {
              if (pane !== undefined) dispatch(focusPane({ pane }))
              commands.pick(view, { id, reference: { kind: "chat", conversationId } })
              sidebar?.dispatch({ type: "workspaceMoved" })
              dispatch(openAppView({ app: view, beside: opens === "beside" }))
            }}
          >
            <DesktopIcon name={opens === "beside" ? "openBeside" : "open"} />
            {title}
          </MenuItem>
        ))}
      </MenuGroup>
    </Fragment>
  ))
}
