import { projectToRead } from "../../application/usecases/chat-base"
import { entry } from "../../application/workspace-state"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { projectBranchesAnswered, projectBranchesAsked, projectBranchesMissed } =
  workspaceActions

export const chooseBase = workspaceActions.baseChosen

interface Waiting {
  readonly ended: Promise<"look-again" | "read-ended">
  readonly end: (why: "look-again" | "read-ended") => void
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
      waitingFor(workspace).get(projectId)?.end("look-again")
    } catch (error) {
      console.warn("Could not read a project's branches", error)
      dispatch(projectBranchesMissed({ projectId, ask }))
    }
  }
}

export function startInOwnWorktree(own: boolean): WorkspaceCommand {
  return (dispatch, _getState, { workspace }) => {
    dispatch(workspaceActions.startsInOwnWorktreeSet({ own }))
    for (const { end } of [...waitingFor(workspace).values()]) end("look-again")
  }
}

function branchesWaitedFor(projectId: string): WorkspaceCommand<Waiting["ended"]> {
  return (dispatch, _getState, { workspace }) => {
    const waiting = waitingFor(workspace)
    const held = waiting.get(projectId)
    if (held) return held.ended
    let resolve: Waiting["end"] = () => {}
    const ended: Waiting["ended"] = new Promise((done) => (resolve = done))
    const mine: Waiting = {
      ended,
      end: (why) => {
        if (waiting.get(projectId) === mine) waiting.delete(projectId)
        resolve(why)
      },
    }
    waiting.set(projectId, mine)
    void dispatch(readBranches(projectId)).then(() => mine.end("read-ended"))
    return ended
  }
}

export function usualPlaceFound(sessionId: string): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState) => {
    const toRead = () => projectToRead(getState().workspace, sessionId)
    let project = toRead()
    while (project !== undefined) {
      const why = await dispatch(branchesWaitedFor(project))
      const next = toRead()
      if (why === "read-ended" && next === project) return false
      project = next
    }
    return true
  }
}
