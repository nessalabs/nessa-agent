import {
  Refusal,
  refusalCode,
  type ClientGroups,
  type SessionWorkOutcome,
} from "@nessa/client/internal"
import type { WorkSource } from "../../application/ports"
import type { ChatIds } from "../../model/chat-place"
import { unconfirmed, type WorkAnswer, type WorkObstacle } from "../../model/chat-work"

export type WorkCalls = {
  readonly sessions: Pick<ClientGroups["sessions"], "getWork" | "addWork" | "undoWork">
}

const obstacles: Record<SessionWorkOutcome, WorkObstacle | null> = {
  done: null,
  nothing_new: null,
  nothing_to_undo: null,
  no_worktree: null,
  other_repository: "other-repository",
  worktree_unfinished: "worktree-unfinished",
  worktree_unreadable: "worktree-unreadable",
  worktree_on_other_branch: "worktree-on-other-branch",
  conflict: "conflict",
  combining: null,
  open_edits: "open-edits",
  branch_gone: "branch-gone",
  branch_in_use: "branch-in-use",
  branch_moving: "branch-moving",
  project_unfinished: "project-unfinished",
  being_set_up: "being-set-up",
}

export function workGateway(
  connected: (gatewayId: string) => Promise<WorkCalls>,
  { runsOn }: Pick<ChatIds, "runsOn">,
  newId: () => string,
): WorkSource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = runsOn(sessionId)
    return { sessions: (await connected(gatewayId)).sessions, sessionId: rawId }
  }
  return {
    async read(id) {
      const { sessions, sessionId } = await reach(id)
      return (await sessions.getWork({ sessionId })).work ?? null
    },
    async change(id, change): Promise<WorkAnswer> {
      try {
        const { sessions, sessionId } = await reach(id)
        const asked = { sessionId, requestId: newId() }
        const { outcome, files, truncated } = await (change === "add"
          ? sessions.addWork(asked)
          : sessions.undoWork(asked))
        const why = obstacles[outcome]
        return why === null ? "settled" : { why, files, more: truncated }
      } catch (error) {
        if (refusalCode(error) === "turn_running")
          return { ...unconfirmed, why: "at-work" }
        console.warn("A chat's work was not changed as asked", error)
        const isRefused = error instanceof Refusal && error.applied === "no"
        return isRefused ? { ...unconfirmed, why: "not-taken" } : unconfirmed
      }
    },
  }
}
