import type { PaneKey } from "../../../split-panes/model/pane-layout"
import type { TerminalFit } from "../../application/ports"
import {
  focusedChannel,
  paneShowingItem,
  type WorkspaceState,
} from "../../application/workspace-state"
import { terminalItem } from "../../model/pane-item"
import {
  TerminalOpenError,
  terminalsById,
  type TerminalEntry,
} from "../../model/terminal"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const startFit: TerminalFit = { cols: 100, rows: 30 }

export function terminalTargetChannel(
  state: WorkspaceState,
  channelId?: string,
): string | undefined {
  return channelId || focusedChannel(state) || state.view.channelId || undefined
}

export function newTerminal(
  options: {
    channelId?: string
    beside?: boolean
    target?: PaneKey
    isCurrent?: () => boolean
    show?: (terminalId: string) => void
  } = {},
): WorkspaceCommand<Promise<string | undefined>> {
  return async (dispatch, getState, { terminals, newId }) => {
    if (!terminals) return undefined
    const channelId = terminalTargetChannel(getState().workspace, options.channelId)
    const entry = await terminals.open({ kind: "shell", channelId }, newId(), startFit)
    if (options.isCurrent && !options.isCurrent()) {
      void terminals.close(entry.id).catch(() => undefined)
      return undefined
    }
    dispatch(listedNow(entry))
    if (options.show) options.show(entry.id)
    else
      dispatch(
        options.beside
          ? openTerminalBeside({ terminalId: entry.id, target: options.target })
          : workspaceActions.openTerminal({ terminalId: entry.id }),
      )
    return entry.id
  }
}

export function openTerminalBeside(options: {
  terminalId: string
  target?: PaneKey
  replace?: boolean
}): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    dispatch(workspaceActions.openedTerminalBeside({ ...options, room: measure() }))
  }
}

export function runInConversation(options: {
  conversationId: string
  command: string
  requestId: string
  fit: TerminalFit
}): WorkspaceCommand<Promise<TerminalEntry | undefined>> {
  return async (dispatch, _getState, { terminals }) => {
    if (!terminals) return undefined
    const entry = await terminals.open(
      { kind: "run", conversationId: options.conversationId, command: options.command },
      options.requestId,
      options.fit,
    )
    dispatch(listedNow(entry))
    return entry
  }
}

export function interruptTerminal(terminalId: string): WorkspaceCommand<void> {
  return (_dispatch, _getState, { terminals }) => {
    terminals?.input(terminalId, new Uint8Array([3]))
  }
}

function listedNow(entry: TerminalEntry): WorkspaceCommand<void> {
  return (dispatch, getState) => {
    const listed = getState().workspace.terminals
    if (!Object.hasOwn(listed, entry.id))
      dispatch(
        workspaceActions.terminalsListed({
          terminals: { ...listed, ...terminalsById([entry]) },
        }),
      )
  }
}

export function renameTerminal(
  terminalId: string,
  title: string,
): WorkspaceCommand<Promise<void>> {
  return async (_dispatch, _getState, { terminals }) => {
    const name = title.trim()
    if (!terminals || !name) return
    try {
      await terminals.rename(terminalId, name.slice(0, 80))
    } catch (error) {
      console.warn("A terminal was not renamed", error)
    }
  }
}

export function closeTerminal(terminalId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { terminals, newId }) => {
    const panes = getState().workspace.panes
    const pane = panes ? paneShowingItem(panes, terminalItem(terminalId)) : undefined
    if (pane) dispatch(workspaceActions.paneClosed({ pane: pane.key, draftId: newId() }))
    if (!terminals) return
    try {
      await terminals.close(terminalId)
    } catch (error) {
      if (!(error instanceof TerminalOpenError))
        console.warn("A terminal did not close", error)
    }
  }
}
