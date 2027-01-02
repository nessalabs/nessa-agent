import { projectToRead } from "../../application/usecases/chat-base"
import { entry } from "../../application/workspace-state"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { projectBranchesAnswered, projectBranchesAsked, projectBranchesMissed } =
  workspaceActions

export const chooseBase = workspaceActions.baseChosen

interface Waiting {
  readonly ended: Promise<void>
  readonly end: () => void
}

const waitingReads = new WeakMap<object, Map<string, Waiting>>()

function waitingFor(source: object): Map<string, Waiting> {
  const held = waitingReads.get(source) ?? new Map<string, Waiting>()
  waitingReads.set(source, held)
  return held
}

export function readBranches(projectId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { channels, workspace }) => {
    dispatch(projectBranchesAsked({ projectId }))
    const ask = entry(getState().workspace.branchReads, projectId)?.asked ?? 0
    try {
      const branches = (await channels?.branches?.(projectId)) ?? null
      dispatch(projectBranchesAnswered({ projectId, ask, branches }))
      waitingFor(workspace).get(projectId)?.end()
    } catch (error) {
      console.warn("Could not read a project's branches", error)
      dispatch(projectBranchesMissed({ projectId, ask }))
    }
  }
}

function branchesWaitedFor(projectId: string): WorkspaceCommand<Promise<void>> {
  return (dispatch, _getState, { workspace }) => {
    const waiting = waitingFor(workspace)
    const held = waiting.get(projectId)
    if (held) return held.ended
    let resolve = () => {}
    const ended = new Promise<void>((done) => (resolve = done))
    const mine: Waiting = {
      ended,
      end: () => {
        if (waiting.get(projectId) === mine) waiting.delete(projectId)
        resolve()
      },
    }
    waiting.set(projectId, mine)
    void dispatch(readBranches(projectId)).then(mine.end)
    return ended
  }
}

export function usualPlaceFound(sessionId: string): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState) => {
    const toRead = () => projectToRead(getState().workspace, sessionId)
    let project = toRead()
    while (project !== undefined) {
      await dispatch(branchesWaitedFor(project))
      const next = toRead()
      if (next === project) return false
      project = next
    }
    return true
  }
}
